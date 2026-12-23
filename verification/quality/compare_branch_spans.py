"""Compare true/false LLVM branch outcomes only on exactly matching, unchanged file spans."""
import argparse
import hashlib
import json
from collections import Counter
from pathlib import Path
from compare_coverage import checked

def digest(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()

def spans(f, expected):
    by_side={}
    for b in f['branches']:
        if not (len(b)>=6 and all(type(n) is int and n>=0 for n in b[:6])):raise ValueError('Malformed LLVM branch')
        for side in range(2):
            k=(*b[:4],side)
            by_side[k]=by_side.get(k,False) or b[4+side]>0
    llvm=f['summary']['branches']
    measured=(expected['total'],expected['hit'])
    if measured!=(llvm['count'],llvm['covered']):raise ValueError('Export inconsistent with published summary')
    # A decision can share a physical span. Don't assign a synthetic identity to it.
    if (len(by_side),sum(by_side.values()))!=measured:return None
    return by_side

def extract(path, rev, files):
    data=json.loads(path.read_bytes()); found={}
    for unit in data['data']:
        for f in unit['files']:
            label=f['filename']; tail=label.split('/product/',1)
            if len(tail)!=2 or tail[1] not in files:continue
            if Path(tail[0]).name!=rev[:7] or tail[1] in found:raise ValueError('Mixed or duplicated LLVM source file')
            found[tail[1]]=f
    if found.keys()!=files.keys():raise ValueError('Missing LLVM source files')
    return found

def compare(source_a,source_b,export_a,export_b):
    ra,ha,ga,ma,*ta=source_a;rb,hb,gb,mb,*tb=source_b
    if ta!=tb:raise ValueError('Compiler, LLVM or upstream pin differs')
    ax=extract(export_a,ra,ma);bx=extract(export_b,rb,mb)
    groups={};rows=[];excluded=Counter()
    for f in sorted(ma.keys()|mb.keys()):
        if f not in ma or f not in mb:excluded['different_file_domain']+=1;continue
        if ga[f]!=gb[f] or ha[f]!=hb[f]:excluded['changed_blob_or_group']+=1;continue
        am,bm=ma[f]['branches'],mb[f]['branches']
        if am['total']!=bm['total']:excluded['unequal_denominator']+=1;continue
        a,b=spans(ax[f],am),spans(bx[f],bm)
        if a is None or b is None:excluded['physical_spans_not_unique_in_summary']+=1;continue
        if a.keys()!=b.keys():excluded['unequal_span_sets']+=1;continue
        if not a:excluded['no_compiled_branches']+=1;continue
        plus=[[*k[:4],'true' if k[4]==0 else 'false'] for k in sorted(a) if b[k] and not a[k]]
        minus=[[*k[:4],'true' if k[4]==0 else 'false'] for k in sorted(a) if a[k] and not b[k]]
        g=groups.setdefault(ga[f],Counter())
        g.update(files=1,matched_sides=len(a),previous_hit=sum(a.values()),current_hit=sum(b.values()),gained=len(plus),lost=len(minus))
        if plus or minus:rows.append(dict(file=f,git_blob=ha[f],group=ga[f],denominator=len(a),previous_hit=sum(a.values()),current_hit=sum(b.values()),gained=plus,lost=minus))
    for c in groups.values():
        if c['current_hit']-c['previous_hit']!=c['gained']-c['lost']:raise ValueError('Bad partition')
    return dict(previous_product=ra,current_product=rb,previous_export_sha256=digest(export_a),current_export_sha256=digest(export_b),include_by_group=groups,excluded_file_counts=excluded,changed_span_sides=rows,
                scope='Same Git blob, compiler, per-file LLVM branch denominator and exact source-span/side set in the combined workspace + CLI exports. OR over duplicate physical spans must reproduce both independent LLVM count/hit summaries. Exclusions here affect only this additional paired comparison, never total coverage. These are execution observations, not proof of semantic correctness.')

def export_identity(directory, raw):
    """Use a digest captured independently of enumeration; .61 already published one."""
    manifest=json.loads((directory/'manifest.json').read_bytes())
    expected=manifest.get('full_llvm_export_sha256')
    if not expected:
        name='p19-rest-production-branches.json'
        proof=directory/name
        if digest(proof)!=manifest['receipts_sha256'][name]:raise ValueError('Historical witness differs from manifest')
        saved=json.loads(proof.read_bytes())
        if saved['new_subject']!=manifest['product_commit'][:7]:raise ValueError('Historical witness subject differs')
        expected=saved['current_llvm_export_sha256']
    h=digest(raw)
    if h!=expected:raise ValueError('Full LLVM export does not match independently recorded digest')
    return h

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    for n in ('previous','current','repo','upstream','previous_export','current_export','output'):p.add_argument(n,type=Path)
    a=p.parse_args()
    identities=export_identity(a.previous,a.previous_export),export_identity(a.current,a.current_export)
    z=compare(checked(a.previous,a.repo,a.upstream),checked(a.current,a.repo,a.upstream),a.previous_export,a.current_export)
    if (z['previous_export_sha256'],z['current_export_sha256'])!=identities:raise ValueError('Export changed during comparison')
    a.output.write_text(json.dumps(z,indent=2)+'\n')
