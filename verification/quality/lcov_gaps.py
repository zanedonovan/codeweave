"""Optional, count-reconciled source line and branch-outcome gap diagnostic.

The official strict coverage JSON is the sole denominator. LCOV rows can
locate missing outcomes by physical line only when every file count agrees.
No true/false inference, source text, raw counters or absolute labels emitted.
"""
import collections
import hashlib
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

from branch_coordinates import (EXPORT_BYTES, EXPORT_TIMEOUT, MAP_BYTES,
    MAX_FILES, _limit_export, roster_state, safe_relative, tracked_blobs, tracked_source)

DIMENSIONS=('lines','branches')
MAX_RECORDS=32_768
MAX_RECORD_ROWS=200_000
MAX_STREAM_ROWS=4_000_000
MAX_ROW_BYTES=16_384
MAX_SOURCE_TOTAL=64*1024*1024
NUMBER=re.compile(rb'[0-9]{1,20}\Z')
LIMIT=(1<<64)-1


def number(raw, positive=False):
    if not NUMBER.fullmatch(raw):
        raise ValueError('invalid integer')
    value=int(raw)
    if value>LIMIT or (positive and value==0):
        raise ValueError('integer outside bounds')
    return value


def official_counts(report,strict):
    """Check exact official per-file strict values and aggregate counters."""
    if len(strict)>MAX_FILES:
        raise ValueError('strict roster budget')
    result={}
    for path,row in strict.items():
        if not isinstance(path,str) or report['per_file'][path]!=row:
            raise ValueError('official file roster mismatch')
        values={}
        for dim in DIMENSIONS:
            total,hit=row[dim]['total'],row[dim]['hit']
            if type(total) is not int or type(hit) is not int or not 0<=hit<=total:
                raise ValueError('invalid official count')
            values[dim]=(total,hit)
        result[path]=values
    for dim in DIMENSIONS:
        actual=report['strict_first_party_without_separate_test_modules'][dim]
        if type(actual['total']) is not int or type(actual['hit']) is not int:
            raise ValueError('invalid official aggregate')
        if (sum(v[dim][0] for v in result.values()),sum(v[dim][1] for v in result.values()))!=(actual['total'],actual['hit']):
            raise ValueError('official aggregate mismatch')
    return result


class Record:
    """Only one selected file's LCOV rows are held at a time."""
    def __init__(self):
        self.rows={'lines':{},'branches':{}}
        self.totals={}
        self.reasons={}
        self.input_rows=0

    def refuse(self,dim,reason):
        # First deterministic reason; preserve independence of the dimensions.
        self.reasons.setdefault(dim,reason)
        self.rows[dim].clear()

    def parse(self,line):
        self.input_rows+=1
        if self.input_rows>MAX_RECORD_ROWS:
            for dim in DIMENSIONS:self.refuse(dim,'record_row_limit')
            return
        key,sep,data=line.partition(b':')
        if not sep:
            for dim in DIMENSIONS:self.refuse(dim,'unsupported_record_field')
            return
        if key in (b'FNF',b'FNH'):
            # Observed in the pinned LLVM export even with --skip-functions.
            # Ignore values after bounded numeric validation; no function rows.
            try:
                if key in self.totals:raise ValueError('duplicate function summary')
                self.totals[key]=number(data)
            except ValueError:
                for dim in DIMENSIONS:self.refuse(dim,'invalid_function_summary')
            return
        if key in (b'LF',b'LH',b'BRF',b'BRH'):
            dim='lines' if key.startswith(b'L') else 'branches'
            if dim in self.reasons:return
            if key in self.totals:
                self.refuse(dim,'duplicate_record_total')
                return
            try:self.totals[key]=number(data)
            except ValueError:self.refuse(dim,'invalid_record_total')
            return
        if key not in (b'DA',b'BRDA'):
            for dim in DIMENSIONS:self.refuse(dim,'unsupported_record_field')
            return
        dim='lines' if key==b'DA' else 'branches'
        if dim in self.reasons:return
        try:
            parts=data.split(b',')
            if dim=='lines':
                # Pinned LLVM emits DA:<line>,<count>; checksum variants
                # are not admitted by this deliberately narrow parser.
                if len(parts)!=2:raise ValueError('DA shape')
                identity=number(parts[0],positive=True)
                hit=number(parts[1])>0
            else:
                if len(parts)!=4:raise ValueError('BRDA shape')
                identity=(number(parts[0],positive=True),number(parts[1]),number(parts[2]))
                # LCOV '-' is a no-observed-execution marker. Neither it nor
                # a numeric zero identifies a true/false semantic outcome.
                hit=False if parts[3]==b'-' else number(parts[3])>0
        except ValueError:
            self.refuse(dim,'invalid_data_row')
            return
        if identity in self.rows[dim]:
            self.refuse(dim,'duplicate_data_identity')
            return
        self.rows[dim][identity]=hit

    def reduce(self,dim,expected,physical_lines):
        if dim in self.reasons:return None,self.reasons[dim]
        total,hit=expected
        keys=(b'LF',b'LH') if dim=='lines' else (b'BRF',b'BRH')
        if any(key not in self.totals for key in keys):
            return None,'missing_record_total'
        if self.totals[keys[0]]!=total:return None,'record_total_mismatch'
        if self.totals[keys[1]]!=hit:return None,'record_hit_mismatch'
        rows=self.rows[dim]
        if len(rows)!=total:return None,'data_row_count_mismatch'
        if sum(rows.values())!=hit:return None,'data_hit_count_mismatch'
        if dim=='lines':
            if any(line>physical_lines for line in rows):return None,'line_outside_source'
            return sorted(line for line,covered in rows.items() if not covered),None
        if any(k[0]>physical_lines for k in rows):return None,'line_outside_source'
        # Unique LCOV branch identities are only accounting keys, never
        # exposed or translated to source true/false, range or runtime.
        per_line=collections.Counter(k[0] for k,covered in rows.items() if not covered)
        return [[n,count] for n,count in sorted(per_line.items())],None


def records(stream,labels):
    """Single-pass bounded binary parser. Foreign labels are never opened."""
    total_bytes=total_rows=count=0
    in_record=False
    current=None
    record=None
    while True:
        raw=stream.readline(MAX_ROW_BYTES+1)
        if not raw:break
        total_bytes+=len(raw);total_rows+=1
        if len(raw)>MAX_ROW_BYTES or total_bytes>EXPORT_BYTES or total_rows>MAX_STREAM_ROWS:
            raise ValueError('LCOV stream limit')
        if not raw.endswith(b'\n'):raise ValueError('unterminated LCOV row')
        line=raw[:-1]
        if line.startswith(b'SF:'):
            if in_record:raise ValueError('nested LCOV record')
            count+=1
            if count>MAX_RECORDS:raise ValueError('LCOV record limit')
            in_record=True
            current=labels.get(line[3:])
            record=Record() if current is not None else None
        elif line==b'end_of_record':
            if not in_record:raise ValueError('orphan LCOV terminator')
            if current is not None:yield current,record
            in_record=False;current=None;record=None
        elif in_record:
            if record is not None:record.parse(line)
        elif not (line.startswith(b'TN:') or line==b''):
            raise ValueError('LCOV row outside record')
    if in_record:raise ValueError('unterminated LCOV record')


def source_inventory(root,counts,blobs,read_source=tracked_source):
    """Git blob authority, not LCOV paths. Keep only hash and line count."""
    budget=MAX_SOURCE_TOTAL
    result={}
    for path,values in sorted(counts.items()):
        if not any(total>hit for total,hit in values.values()):continue
        if not safe_relative(path) or path not in blobs:
            result[path]=(None,'unqualified_source')
            continue
        if budget<=0:
            result[path]=(None,'source_budget')
            continue
        try:
            source=read_source(root,path,blobs[path])
        except (OSError,ValueError):
            result[path]=(None,'unqualified_source')
            continue
        budget-=len(source)
        if budget<0:
            result[path]=(None,'source_budget')
            continue
        line_count=source.count(b'\n')+int(bool(source) and not source.endswith(b'\n'))
        result[path]=((hashlib.sha256(source).hexdigest(),line_count),None)
    return result


def base_receipt(revision,counts):
    return {'schema':1,'revision':revision if isinstance(revision,str) and re.fullmatch(r'[a-f0-9]{40}',revision) else None,
            'status':'refused','dimensions':{
                dim:{'official':{'total':sum(v[dim][0] for v in counts.values()),'hit':sum(v[dim][1] for v in counts.values())},
                     'mapped_missing':0,'unattributed_missing':sum(v[dim][0]-v[dim][1] for v in counts.values()),
                     'unattributed_by_reason':{},'files':[],'unattributed_files':[]} for dim in DIMENSIONS},
            'scope':'Supplementary LCOV location diagnostic: exact official JSON per-file totals and hits, unique DA line or BRDA tuple, bounded tracked source. Branch groups are [line, missing outcomes], not true/false, intervals or runtime semantics. No denominator or gate change.'}


def reduce_export(root,revision,counts,stream,sources):
    receipt=base_receipt(revision,counts)
    labels={os.fsencode(root/path):path for path,(identity,_) in sources.items() if identity is not None}
    found={}
    for path,record in records(stream,labels):
        if path in found:
            # Remove any earlier valid mapping: there is no unique record.
            found[path]={dim:(None,'duplicate_export_record') for dim in DIMENSIONS}
            continue
        _,physical=sources[path][0]
        found[path]={dim:record.reduce(dim,counts[path][dim],physical) for dim in DIMENSIONS}
    for dim,result in receipt['dimensions'].items():
        reasons=collections.Counter()
        for path,values in sorted(counts.items()):
            total,hit=values[dim];missing=total-hit
            if not missing:continue
            identity,source_error=sources[path]
            if source_error:
                reasons[source_error]+=missing
                continue
            rows,reason=found.get(path,{}).get(dim,(None,'missing_export_record'))
            if reason:
                reasons[reason]+=missing
                # A verified tracked path can identify a refused file; paths
                # without exact source authority remain count-only.
                result['unattributed_files'].append({'file':path,'source_sha256':identity[0],
                    'official':{'total':total,'hit':hit},'missing':missing,'reason':reason})
                continue
            count=len(rows) if dim=='lines' else sum(n for _,n in rows)
            if count!=missing:raise ValueError('missing partition mismatch')
            result['files'].append({'file':path,'source_sha256':identity[0],
                                    'official':{'total':total,'hit':hit},
                                    'missing':count,'locations':rows})
            result['mapped_missing']+=count
        result['unattributed_missing']=sum(reasons.values())
        result['unattributed_by_reason']=dict(sorted(reasons.items()))
        if result['mapped_missing']+result['unattributed_missing']!=result['official']['total']-result['official']['hit']:
            raise ValueError('official missing partition mismatch')
        result['status']='partial' if reasons else 'mapped'
    receipt['status']='partial' if any(r['unattributed_missing'] for r in receipt['dimensions'].values()) else 'mapped'
    return receipt


def profile_digest(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream,'sha256').hexdigest()


def capture(root,report,strict,export_argv,output,private_dir,merged_profile,objects,roster_before,profile_before):
    """Optional independent report; caller has already persisted official JSON."""
    counts=official_counts(report,strict)
    revision=report['commit']
    receipt=base_receipt(revision,counts)
    reason='roster_unavailable'
    summary_sha=hashlib.sha256((json.dumps(report,indent=2)+'\n').encode()).hexdigest()
    roster_sha=profile_sha=export_sha=None
    tmp=None
    def metadata(r):
        r.update(summary_sha256=summary_sha,merged_profile_sha256=profile_sha,
                 llvm_lcov_sha256=export_sha,roster_identity_sha256=roster_sha,
                 workspace_executables=report.get('workspace_executables'))
    try:
        if receipt['revision'] is None or len(objects)!=report['workspace_executables'] or roster_before is None or roster_before!=roster_state(merged_profile,objects):
            raise ValueError('coverage roster changed')
        # Existing roster is exact and ordered; no second merge/discovery.
        roster_sha=hashlib.sha256(json.dumps(roster_before,separators=(',',':')).encode()).hexdigest()
        profile_sha=profile_digest(merged_profile)
        if profile_before is None or profile_sha!=profile_before:
            raise ValueError('merged profile changed')
        reason='source_identity_changed'
        if subprocess.check_output(['git','--no-optional-locks','-C',root,'rev-parse','HEAD'],timeout=30,text=True).strip()!=revision:
            raise ValueError('revision changed')
        blobs=tracked_blobs(root,revision)
        sources=source_inventory(root,counts,blobs)
        reason='export_unavailable'
        with tempfile.TemporaryFile(dir=private_dir) as raw:
            subprocess.run(export_argv,stdout=raw,stderr=subprocess.DEVNULL,check=True,
                           timeout=EXPORT_TIMEOUT,preexec_fn=_limit_export)
            if os.fstat(raw.fileno()).st_size>EXPORT_BYTES:
                raise ValueError('LCOV export size')
            raw.seek(0)
            export_sha=hashlib.file_digest(raw,'sha256').hexdigest()
            raw.seek(0)
            reason='invalid_export'
            receipt=reduce_export(root,revision,counts,raw,sources)
        reason='roster_unavailable'
        if profile_digest(merged_profile)!=profile_sha or roster_before!=roster_state(merged_profile,objects):
            raise ValueError('coverage roster changed')
        reason='source_identity_changed'
        if subprocess.check_output(['git','--no-optional-locks','-C',root,'rev-parse','HEAD'],timeout=30,text=True).strip()!=revision or sources!=source_inventory(root,counts,blobs):
            raise ValueError('source roster changed')
        metadata(receipt)
        rendered=(json.dumps(receipt,separators=(',',':'))+'\n').encode()
        if len(rendered)>MAP_BYTES:
            reason='receipt_limit'
            raise ValueError('receipt size')
    except (OSError,ValueError,KeyError,TypeError,IndexError,subprocess.SubprocessError,RecursionError,MemoryError):
        receipt=base_receipt(revision,counts)
        for result in receipt['dimensions'].values():
            result['status']='refused'
            if result['unattributed_missing']:
                result['unattributed_by_reason']={reason:result['unattributed_missing']}
        metadata(receipt)
        rendered=(json.dumps(receipt,separators=(',',':'))+'\n').encode()
    try:
        with tempfile.NamedTemporaryFile(dir=output.parent,delete=False) as stream:
            tmp=Path(stream.name);stream.write(rendered)
        os.link(tmp,output)
    finally:
        if tmp is not None:tmp.unlink(missing_ok=True)
