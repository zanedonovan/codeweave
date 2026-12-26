"""Optional bounded source-coordinate receipt. Never changes coverage qualification."""
import collections
import hashlib
import json
import os
import re
import resource
import stat
import subprocess
import tempfile
from pathlib import Path

EXPORT_BYTES = 96 * 1024 * 1024
TREE_BYTES = 4 * 1024 * 1024
SOURCE_BYTES = 4 * 1024 * 1024
MAP_BYTES = 8 * 1024 * 1024
MAX_FILES = 4096
MAX_BRANCH_ROWS = 100_000
EXPORT_TIMEOUT = 180
RELATIVE = re.compile(r"crates/[A-Za-z0-9_./-]{1,240}\.rs\Z")
HEX = re.compile(r"[a-f0-9]{40}\Z|[a-f0-9]{64}\Z")

def expected_counts(strict):
    counts={path:(row['branches']['total'],row['branches']['hit']) for path,row in strict.items()}
    if any(type(total) is not int or type(hit) is not int or not 0<=hit<=total for total,hit in counts.values()):
        raise ValueError('invalid official count')
    return counts

def base_receipt(revision, counts):
    total = sum(v[0] for v in counts.values())
    hit = sum(v[1] for v in counts.values())
    return dict(schema=1, revision=revision if isinstance(revision,str) and re.fullmatch(r'[a-f0-9]{40}',revision) else None, status='refused',
                official_strict_branches={'total':total,'hit':hit,'missing':total-hit},
                mapped_missing=0, unattributed_missing=total-hit,
                unattributed_by_reason={}, files=[],
                coordinate_schema=['start_line','start_byte_column','end_line','end_byte_column',
                                   'true_hit','false_hit','region_kind'],
                scope='LLVM one-based byte coordinates; Boolean outcome hits, not runtime semantics. '
                      'Only unique, reconciled first-party file spans. Supplementary diagnostic; '
                      'official counters and exclusions unchanged.')

def safe_relative(path):
    return isinstance(path,str) and RELATIVE.fullmatch(path) and all(
        p not in ('','.','..') for p in path.split('/'))

def _limit_tree():
    resource.setrlimit(resource.RLIMIT_FSIZE,(TREE_BYTES,TREE_BYTES))

def _limit_export():
    resource.setrlimit(resource.RLIMIT_FSIZE,(EXPORT_BYTES,EXPORT_BYTES))

def tracked_blobs(root,revision):
    # Git tree, not LLVM labels or dirty index, supplies exact names/identity.
    with tempfile.TemporaryFile() as output:
        subprocess.run(['git','--no-optional-locks','-C',root,'ls-tree','-r','-z',
                        revision,'--','crates'],stdout=output,stderr=subprocess.DEVNULL,
                       timeout=30,check=True,preexec_fn=_limit_tree)
        output.seek(0)
        raw=output.read(TREE_BYTES+1)
    if len(raw)>TREE_BYTES:
        raise ValueError('tree limit')
    result={}
    for entry in raw.split(b'\0'):
        if not entry:
            continue
        head,sep,path=entry.partition(b'\t')
        if not sep:
            raise ValueError('tree shape')
        mode,kind,oid=head.decode('ascii').split(' ')
        try:
            path=path.decode('utf-8')
        except UnicodeDecodeError:
            continue
        if mode not in ('100644','100755') or kind!='blob' or not safe_relative(path):
            continue
        if not HEX.fullmatch(oid) or path in result or len(result)>=MAX_FILES:
            raise ValueError('tree identity or limit')
        result[path]=oid
    return result

def tracked_source(root,relative,oid):
    if not safe_relative(relative) or not HEX.fullmatch(oid):
        raise ValueError('source identity')
    parts=relative.split('/')
    directory=os.open(root,os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW)
    try:
        for part in parts[:-1]:
            child=os.open(part,os.O_RDONLY|os.O_DIRECTORY|os.O_NOFOLLOW,dir_fd=directory)
            os.close(directory)
            directory=child
        fd=os.open(parts[-1],os.O_RDONLY|os.O_NOFOLLOW|os.O_NONBLOCK,dir_fd=directory)
    finally:
        os.close(directory)
    with os.fdopen(fd,'rb') as stream:
        before=os.fstat(stream.fileno())
        if not stat.S_ISREG(before.st_mode) or before.st_nlink!=1 or before.st_size>SOURCE_BYTES:
            raise ValueError('source mode or limit')
        source=stream.read(SOURCE_BYTES+1)
        after=os.fstat(stream.fileno())
    if len(source)!=before.st_size or (before.st_size,before.st_mtime_ns,before.st_ctime_ns)!=(
            after.st_size,after.st_mtime_ns,after.st_ctime_ns):
        raise ValueError('source changed')
    algorithm='sha1' if len(oid)==40 else 'sha256'
    blob=hashlib.new(algorithm,b'blob '+str(len(source)).encode()+b'\0'+source).hexdigest()
    if blob!=oid:
        raise ValueError('source differs from tracked blob')
    return source

def branch_rows(file,expected,source):
    summary=file['summary']['branches']
    if any(type(summary[k]) is not int for k in ('count','covered')) or (summary['count'],summary['covered'])!=expected:
        raise ValueError('summary mismatch')
    rows=file['branches']
    if not isinstance(rows,list) or len(rows)>MAX_BRANCH_ROWS or len(rows)*2!=expected[0]:
        raise ValueError('branch count')
    locations=collections.Counter();checked=[]
    lines=source.split(b'\n')
    hit=0
    for b in rows:
        # LLVM tuple: start/end line+column, true/false, file/expanded-file indices, kind.
        if not isinstance(b,list) or len(b)!=9 or any(type(n) is not int or n<0 for n in b):
            raise ValueError('branch schema')
        sl,sc,el,ec,true,false,file_index,expanded_index,kind=b
        coord=tuple(b[:4]);locations[coord]+=1
        t,f=true>0,false>0
        hit+=t+f
        # Attribute only physical file spans with explicit zero file/expansion
        # indices. Other rows still contribute the official independent counts.
        physical=(kind==4 and file_index==0 and expanded_index==0 and 1<=sl<=el<=len(lines)
                  and 1<=sc<=len(lines[sl-1])+1 and 1<=ec<=len(lines[el-1])+1
                  and (sl,sc)<(el,ec))
        checked.append((coord,t,f,kind,physical))
    if hit!=expected[1]:
        raise ValueError('branch hit count')
    missed=[];unattributed=0
    for coord,t,f,kind,physical in checked:
        if t and f:continue
        if not physical or locations[coord]!=1:
            unattributed+=int(not t)+int(not f)
            continue
        missed.append([*coord,t,f,kind])
    return sorted(missed),unattributed

def reduce_export(root,revision,strict,export,blobs,read_source=tracked_source):
    counts=expected_counts(strict)
    receipt=base_receipt(revision,counts)
    # Values from LLVM are lookup keys only, never output filenames.
    labels={str(root/p):p for p in counts if safe_relative(p) and p in blobs}
    found={}
    duplicate=set()
    units=export['data']
    if not isinstance(units,list) or len(units)!=1 or not isinstance(units[0]['files'],list):
        raise ValueError('export shape')
    for row in units[0]['files']:
        path=labels.get(row['filename'])
        if path is None:
            continue
        if path in found:
            duplicate.add(path)
        found[path]=row
    unattributed=collections.Counter()
    for path,expected in sorted(counts.items()):
        missing=expected[0]-expected[1]
        if not missing:
            continue
        if path not in blobs or not safe_relative(path):
            reason='unqualified_source'
        elif path in duplicate or path not in found:
            reason='missing_or_duplicate_export_file'
        else:
            try:
                source=read_source(root,path,blobs[path])
            except (OSError,ValueError):
                reason='unqualified_source'
            else:
                try:
                    rows,ambiguous=branch_rows(found[path],expected,source)
                except (KeyError,TypeError,ValueError,IndexError):
                    reason='unreconciled_or_ambiguous_spans'
                else:
                    attributed=sum((not b[4])+(not b[5]) for b in rows)
                    if attributed+ambiguous!=missing:
                        raise ValueError('missing partition')
                    if attributed:
                        receipt['files'].append(dict(file=path,source_sha256=hashlib.sha256(source).hexdigest(),
                                                     official_branches={'total':expected[0],'hit':expected[1]},
                                                     missing_outcomes=attributed,branches=rows))
                        receipt['mapped_missing']+=attributed
                    if ambiguous:unattributed['unreconciled_or_ambiguous_spans']+=ambiguous
                    continue
        unattributed[reason]+=missing
    receipt['unattributed_missing']=sum(unattributed.values())
    receipt['unattributed_by_reason']=dict(sorted(unattributed.items()))
    if receipt['mapped_missing']+receipt['unattributed_missing']!=receipt['official_strict_branches']['missing']:
        raise ValueError('missing partition')
    receipt['status']='mapped' if not unattributed else 'partial'
    return receipt

def roster_state(merged_profile,objects):
    # Compare exact ordered filesystem identities around the official and
    # optional exports without rehashing every large coverage executable.
    rows=[]
    for path in (merged_profile,*objects):
        item=Path(path).stat()
        if not stat.S_ISREG(item.st_mode):
            raise ValueError('nonregular coverage object')
        rows.append((item.st_dev,item.st_ino,item.st_size,item.st_mtime_ns,item.st_ctime_ns))
    return rows

def capture(root,report,strict,export_argv,output,private_dir,merged_profile,objects=None,roster_before=None):
    revision=report['commit']
    counts=expected_counts(strict)
    receipt=base_receipt(revision,counts)
    reason='export_unavailable'
    summary_sha=hashlib.sha256((json.dumps(report,indent=2)+'\n').encode()).hexdigest()
    profile_sha=export_sha=roster_sha=None
    tmp=None
    try:
        if not isinstance(revision,str) or not re.fullmatch(r'[a-f0-9]{40}',revision) or sum(v[0] for v in counts.values())!=report['strict_first_party_without_separate_test_modules']['branches']['total'] or sum(v[1] for v in counts.values())!=report['strict_first_party_without_separate_test_modules']['branches']['hit']:
            raise ValueError('summary identity')
        if objects is not None:
            reason='roster_unavailable'
            if roster_before is None or roster_before!=roster_state(merged_profile,objects):
                raise ValueError('coverage roster changed')
            roster_sha=hashlib.sha256(json.dumps(roster_before,separators=(',',':')).encode()).hexdigest()
        reason='export_unavailable'
        with merged_profile.open('rb') as profile:
            profile_sha=hashlib.file_digest(profile,'sha256').hexdigest()
        with tempfile.TemporaryFile(dir=private_dir) as raw:
            subprocess.run(export_argv,stdout=raw,stderr=subprocess.DEVNULL,check=True,
                           timeout=EXPORT_TIMEOUT,preexec_fn=_limit_export)
            if os.fstat(raw.fileno()).st_size>EXPORT_BYTES:
                raise ValueError('export size')
            raw.seek(0)
            export_sha=hashlib.file_digest(raw,'sha256').hexdigest()
            raw.seek(0)
            reason='invalid_or_unqualified_export'
            def unique(pairs):
                result={}
                for key,value in pairs:
                    if key in result:raise ValueError('duplicate export field')
                    result[key]=value
                return result
            data=json.load(raw,object_pairs_hook=unique)
            blobs=tracked_blobs(root,revision)
            receipt=reduce_export(root,revision,strict,data,blobs)
            with merged_profile.open('rb') as profile:
                if hashlib.file_digest(profile,'sha256').hexdigest()!=profile_sha:
                    raise ValueError('profile changed')
            if objects is not None and roster_before!=roster_state(merged_profile,objects):
                reason='roster_unavailable'
                raise ValueError('coverage roster changed')
            if subprocess.check_output(['git','--no-optional-locks','-C',root,'rev-parse','HEAD'],timeout=30,text=True).strip()!=revision:
                raise ValueError('revision changed')
        receipt.update(summary_sha256=summary_sha,merged_profile_sha256=profile_sha,llvm_export_sha256=export_sha,workspace_executables=report.get('workspace_executables'),roster_identity_sha256=roster_sha)
        rendered=(json.dumps(receipt,separators=(',',':'))+'\n').encode()
        if len(rendered)>MAP_BYTES:
            reason='receipt_limit'
            raise ValueError('receipt size')
    except (OSError,ValueError,KeyError,TypeError,IndexError,subprocess.SubprocessError,RecursionError,MemoryError):
        receipt=base_receipt(revision,counts)
        receipt['unattributed_by_reason']={reason:receipt['unattributed_missing']}
        receipt.update(summary_sha256=summary_sha,merged_profile_sha256=profile_sha,llvm_export_sha256=export_sha,workspace_executables=report.get('workspace_executables'),roster_identity_sha256=roster_sha)
        rendered=(json.dumps(receipt,separators=(',',':'))+'\n').encode()
    # Atomic create without overwrite; never partial upload.
    try:
        with tempfile.NamedTemporaryFile(dir=output.parent,delete=False) as stream:
            tmp=Path(stream.name);stream.write(rendered)
        os.link(tmp,output)
    finally:
        if tmp is not None:
            tmp.unlink(missing_ok=True)
