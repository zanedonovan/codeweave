"""Sample actual available blocks/inodes by distinct device. No capacity is inferred from path counts."""
import argparse, json, os, resource, shutil, subprocess, time
from pathlib import Path

def existing(path):
    p=path.resolve()
    while not p.exists(): p=p.parent
    return p

def snapshot(paths):
    volumes={};labels={}
    for name,p in paths.items():
        p=existing(p)
        dev=p.stat().st_dev;key='%d:%d'%(os.major(dev),os.minor(dev))
        labels[name]=key
        if key in volumes:continue
        s=os.statvfs(p)
        volumes[key]=dict(capacity_bytes=s.f_blocks*s.f_frsize,free_bytes=s.f_bfree*s.f_frsize,
                         available_bytes=s.f_bavail*s.f_frsize,available_inodes=s.f_favail,
                         total_inodes=s.f_files,block_size=s.f_frsize)
    return dict(targets=labels,filesystems=volumes)

def identity(paths):
    seen={}; limits=resource.getrlimit(resource.RLIMIT_FSIZE)
    for p in paths.values():
        p=existing(p);d=p.stat().st_dev;key='%d:%d'%(os.major(d),os.minor(d))
        if key in seen:continue
        raw=subprocess.check_output(['findmnt','-n','-T',p,'-o','TARGET,FSTYPE,OPTIONS'],text=True).split()
        assert len(raw)==3;opts=raw[-1].split(',')
        seen[key]=dict(mount=raw[0],fs_type=raw[1],mount_quota_options=[v for v in opts if 'quota' in v],
                       quota_tool_available=bool(shutil.which('quota')),process_file_size_limit=list(limits),
                       quota_note='statvfs available blocks are measured for this caller. Absence of a quota option or utility is not evidence that no external limit exists.')
    return seen

def update(low,stage,reading):
    for dev,v in reading['filesystems'].items():
        z=low.setdefault(stage,{}).setdefault(dev,{'samples':0,'available_bytes_low':v['available_bytes'],'available_inodes_low':v['available_inodes']})
        z['samples']+=1
        z['available_bytes_low']=min(z['available_bytes_low'],v['available_bytes'])
        z['available_inodes_low']=min(z['available_inodes_low'],v['available_inodes'])

def monitor(root,scratch,output):
    paths={'cargo_target':root/'cov','helper_target':root/'probe-target','linker_tmp':root/'temp',
           'raw_workspace_profiles':root/'profiles','raw_external_cli':root/'external',
           'report_and_merge':root,'verified_elf_overflow':scratch}
    start=snapshot(paths); mounts=identity(paths);low={};peak={};sample_count=0;last=0
    milestone=None;stages={};last_link={};tests_began=False;offset=0
    while True:
        t=time.monotonic();stagefile=root/'resource-stage';stage=stagefile.read_text().strip() if stagefile.is_file() else 'preflight'
        if not stage:time.sleep(.02);continue
        # A profile-level milestone can include late linking/concurrent tests. The
        # separately captured actual native linker flag below is not inferred from file names.
        reading=snapshot(paths)
        build_log=root/'build.log'
        if stage=='cargo-compile-and-test' and build_log.exists():
            with build_log.open('rb') as f:
                f.seek(offset);chunk=f.read();offset=f.tell()
            if b'Running ' in chunk:tests_began=True
            if tests_began:update(low,'cargo-test-runner-started',reading)
        update(low,stage,reading);sample_count+=1
        likely=stage in ('cargo-compile-and-test','cargo-link-only','helper-build')
        if likely:
            for proc in Path('/proc').glob('[0-9]*/comm'):
                try:
                    if proc.read_text().strip() not in ('rust-lld','ld','ld.bfd','ld.lld','lld','gold'):continue
                    cwd=(proc.parent/'cwd').readlink()
                    if not cwd.is_relative_to(root):continue
                    update(low,stage+'-observed-native-linker',reading);last_link[stage]=dict(when_unix=int(time.time()),observed=reading);break
                except (PermissionError,FileNotFoundError,ProcessLookupError):continue
        if stage!=milestone or t-last>=25 or stage=='finished':
            # Allocated group totals are for this output tree only. They are never added to
            # statvfs free space, and brief peaks between samples can be missed.
            for k,sub in [('helper_target','probe-target'),('coverage_target','cov'),('linker_tmp','temp'),('workspace_profraw','profiles'),('runtime_profraw','external'),('verified_elf_overflow',None)]:
                p=(root/sub) if sub else scratch
                if not p.is_dir():continue
                try:n=int(subprocess.check_output(['du','-s','-B1','--',p],stderr=subprocess.DEVNULL,text=True).split()[0])
                except (subprocess.CalledProcessError,IndexError):continue
                sz=peak.setdefault(stage,{});sz[k]=max(sz.get(k,0),n)
            # Files from the exporter and final aggregate collector are disjoint
            # from Cargo's linked executables and can peak later than linking.
            for k,group_paths in {
                'merge_and_exports':[root/n for n in ('full-cov.json','coverage-workspace.json','coverage-workspace-and-external.json','merged-line-gaps.json','uncovered.json')],
                'qa_report':[root.parent.parent/'rust/verification/quality'/root.name],
            }.items():
                nums=[]
                for path in group_paths:
                    try:
                        if path.is_file():nums.append(path.stat().st_blocks*512)
                        elif path.is_dir():nums.append(int(subprocess.check_output(['du','-s','-B1','--',path],text=True,stderr=subprocess.DEVNULL).split()[0]))
                    except (OSError,ValueError,subprocess.CalledProcessError):continue
                if nums:
                    sz=peak.setdefault(stage,{});sz[k]=max(sz.get(k,0),sum(nums))
            last=t
        if stage!=milestone:stages.setdefault(stage,dict(first_observed_unix=int(time.time())));milestone=stage
        stages[stage]['last_observed_unix']=int(time.time())
        if stage=='finished' or sample_count%5==1:
            tmp=output.with_suffix('.partial')
            tmp.write_text(json.dumps(dict(start=start,filesystems=mounts,terminal=reading,samples=sample_count,
               last_observed_linker=last_link,per_stage_low_water=low,per_stage_sampled_write_group_max_bytes=peak,stage_intervals=stages,
               scope='Distinct filesystem available blocks/inodes, sampled not exact peak; no overlapping free-space sums. du groups can share hardlinks or change concurrently. No unreported quota is assumed. First/last sample times in UTC Unix seconds.'),indent=2)+'\n');tmp.replace(output)
        if stage=='finished':return
        time.sleep(2)

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('root',type=Path);p.add_argument('scratch',type=Path);p.add_argument('output',type=Path)
    a=p.parse_args();monitor(a.root.resolve(),a.scratch.resolve(),a.output.resolve())
