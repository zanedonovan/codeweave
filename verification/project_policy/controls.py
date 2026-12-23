"""Observe the public CLI and SQLite after live, staged and rejected config changes."""
import argparse,hashlib,json,os,sqlite3,subprocess,tempfile
from pathlib import Path

def run(cli):
 with tempfile.TemporaryDirectory() as work:
    tmp=Path(work).resolve();root=tmp/'checkout';root.mkdir();db=tmp/'index.sqlite';cfg=root/'spannercg.json'
    def command(*args,archive=db,ok=True):
        p=subprocess.run([cli,'--db',archive,'--repo','one',*args],capture_output=True,timeout=45)
        if ok:
            if p.returncode:raise AssertionError((str(args[0]),p.stderr.decode()[-800:]))
            return json.loads(p.stdout)
        if p.returncode==0:raise AssertionError('unexpected command success')
        assert b'FORBIDDEN-INPUT' not in p.stderr and not p.stdout
        return p.stderr.decode()
    def policy():return command('project-config',root)
    def write(v):cfg.write_text(json.dumps(v))
    def state(cx):
        return [cx.execute('select revision from repo where id=?',('one',)).fetchone()[0],
                cx.execute('select path,language,json_extract(data,"$.contentHash") from file where repo=? order by path',('one',)).fetchall(),
                cx.execute('select id,name,language,path from node where repo=? order by id',('one',)).fetchall(),
                cx.execute('select src,dst,kind,line,col,provenance from edge where repo=? order by src,dst,kind,line,col,provenance',('one',)).fetchall()]
    def edition_digest(edition):return hashlib.sha256(json.dumps(edition,separators=(",",":")).encode()).hexdigest()
    def no_source(cx):assert cx.execute('select count(*) from file where repo=? and source is not null',('one',)).fetchone()[0]==0
    (root/'ignored').mkdir();(root/'nested').mkdir();(root/'.gitignore').write_text('ignored/\n')
    (root/'main.h').write_text('int header_marker(void) { return 1; }\n');(root/'ignored/hidden.h').write_text('int not_selected(void){return 9;}')
    (root/'ignored/a.foo').write_text('export function allowedCustom(){return 2;}\n')
    (root/'nested/keep.ts').write_text('export const relaunched=2;\n');(root/'nested/ban.ts').write_text('export const remainedPrivate=4;\n')
    a={'include':['ignored/*.foo'],'exclude':['nested/*.ts','!nested/keep.ts'],'extensions':{'FOO':'typescript','.H':'cpp'},'unknownPrivate':'FORBIDDEN-INPUT'}
    write(a);v=policy();assert v['include']==a['include'] and v['exclude']==a['exclude'] and v['extensions']=={'.foo':'typescript','.h':'cpp'} and 'FORBIDDEN-INPUT' not in str(v)
    # Rule text is not whitespace-trimmed: the final escaped space is meaningful.
    lexical=['file\\ ','# comment','!negated.ts','a/**','a/**']
    write(dict(a,exclude=lexical));assert policy()['exclude']==lexical;write(a)
    report=command('index',root);assert report['provenance']['immutable'] is False
    with sqlite3.connect(db,isolation_level=None) as held,sqlite3.connect(db,isolation_level=None) as live:
        held.execute('begin');old=state(held);no_source(held)
        m={p:l for p,l,_ in old[1]};assert m.get('main.h')=='cpp' and m.get('ignored/a.foo')=='typescript' and 'nested/keep.ts'in m and 'nested/ban.ts' not in m and 'ignored/hidden.h' not in m
        # Same bytes at all code files. Only rule order and two extension modes change.
        b=dict(a,extensions={'.foo':'javascript','h':'c'},exclude=['!nested/keep.ts','nested/*.ts']);write(b)
        updated=command('sync',root);cur=state(live);assert updated['revision']==cur[0]!=old[0] and state(held)==old
        m={p:l for p,l,_ in cur[1]};assert m.get('main.h')=='c' and m.get('ignored/a.foo')=='javascript' and 'nested/keep.ts' not in m and 'ignored/hidden.h' not in m;no_source(live)
        clean=tmp/'clean.sqlite';clean_report=command('index',root,archive=clean);assert clean_report['provenance']['immutable'] is False and updated['provenance']['immutable'] is False
        with sqlite3.connect(clean) as fresh:
            fresh_edition=state(fresh);assert fresh_edition==cur;no_source(fresh)
        old_digest=edition_digest(old);updated_digest=edition_digest(cur);fresh_digest=edition_digest(fresh_edition);assert old_digest!=updated_digest==fresh_digest
        for bad in [b'{"include":[false]}',b'{"extensions":{".h":"cpp","H":"c"}}',b'{"extensions":{"a.b":"go"}}',b'{"extensions":{"h":"FORBIDDEN-INPUT"}}',b'{"include":[],"include":["wider"]}',b'{"extensions":{".a":"c",".a":"c"}}',b'{"x":"'+(b'a'*1048576)+b'"}',b'not UTF8\xff']:
            cfg.write_bytes(bad);command('project-config',root,ok=False);command('sync',root,ok=False);assert state(live)==cur and state(held)==old
        cfg.unlink();other=tmp/'external';other.write_bytes(b'{}')
        for mode in ('symlink','dangling','hard','directory','fifo'):
            if mode=='symlink':cfg.symlink_to(other)
            if mode=='dangling':cfg.symlink_to(tmp/'absent')
            if mode=='hard':os.link(other,cfg)
            if mode=='directory':cfg.mkdir()
            if mode=='fifo':os.mkfifo(cfg)
            command('project-config',root,ok=False);command('sync',root,ok=False);assert state(live)==cur and state(held)==old
            cfg.rmdir() if mode=='directory' else cfg.unlink()
        assert other.read_bytes()==b'{}'
        # An actually missing config is different from the cases above.
        reset=command('sync',root);m={p:l for p,l,_ in state(live)[1]};assert reset['revision']!=cur[0] and m.get('main.h')=='c' and 'ignored/a.foo' not in m
        assert state(held)==old;held.execute('commit');assert state(held)==state(live)
    # Move the checkout under a new parent name. Project identity is evidence, not just file bytes.
    moved=tmp/'moved';root.rename(moved);command('changes',moved,ok=False);command('index',moved);changes=command('changes',moved)
    assert not changes['added'] and not changes['modified'] and not changes['removed']
    # Unrelated selected archive symlink isn't authorized by configuring the checkout.
    link=tmp/'alias.sqlite';link.symlink_to(db);command('status',archive=link,ok=False)
    return dict(binary_sha256=hashlib.sha256(cli.read_bytes()).hexdigest(),ordered_rules=True,normalized_aliases=True,
        config_only_sync_equals_clean=True,pinned_old_revision=old[0],published_revision=cur[0],old_projection_sha256=old_digest,warm_projection_sha256=updated_digest,fresh_projection_sha256=fresh_digest,metadata_only=True,invalid_types_aliases_size_utf8_rejected=True,
        symlink_hardlink_dangling_fifo_dir_unchanged=True,missing_uses_defaults=True,explicit_renamed_checkout_rebind=True,read_alias_refused=True)
if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cli',type=Path,required=True);p.add_argument('--out',type=Path,required=True)
    opt=p.parse_args();d=run(opt.cli.resolve());opt.out.write_text(json.dumps(d,indent=2)+'\n');print(d)
