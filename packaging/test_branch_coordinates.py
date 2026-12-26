"""Synthetic optional branch-coordinate controls; never actual coverage evidence."""
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

QUALITY=Path(__file__).resolve().parents[1]/'verification/quality'
sys.path.insert(0,str(QUALITY))
import branch_coordinates as B
SPEC=importlib.util.spec_from_file_location('coverage_coordinate_control',QUALITY/'coverage.py')
C=importlib.util.module_from_spec(SPEC);SPEC.loader.exec_module(C)

SOURCE=b'if a {\n  b();\n}\n'
A='crates/core/src/a.rs';PEER='crates/core/src/b.rs';ROOT=Path('/fixture')
ROW=[1,1,1,5,8,0,0,0,4]
def strict(a=(2,1),b=(2,1)):
    return {p:{'branches':{'total':t,'hit':h}} for p,(t,h) in [(A,a),(PEER,b)]}
def row(path,branches,counts=(2,1)):
    return {'filename':str(ROOT/path),'summary':{'branches':{'count':counts[0],'covered':counts[1]}},'branches':branches}
def reduce(files,counts=None,blobs=None):
    return B.reduce_export(ROOT,'a'*40,counts or strict(),{'data':[{'files':files}]},blobs or {A:'1'*40,PEER:'2'*40},read_source=lambda *_:SOURCE)

class BranchCoordinates(unittest.TestCase):
    def test_exact_coordinates_and_no_raw_labels(self):
        data=[row(A,[ROW]),row(PEER,[ROW]),{'filename':'/private/DO_NOT_EXPORT.rs','secret':'DO_NOT_EXPORT_SOURCE'}]
        got=reduce(data)
        self.assertEqual(got['status'],'mapped');self.assertEqual(got['mapped_missing'],2);self.assertEqual(got['unattributed_missing'],0)
        self.assertEqual(got['files'][0]['branches'],[[1,1,1,5,True,False,4]])
        self.assertEqual(got['files'][0]['source_sha256'],hashlib.sha256(SOURCE).hexdigest())
        self.assertNotIn('DO_NOT_EXPORT',json.dumps(got));self.assertNotIn('/fixture',json.dumps(got));self.assertNotIn('b();',json.dumps(got))
    def test_affected_files_refuse_independently_and_partition_ambiguity(self):
        peer=row(PEER,[ROW]);faults=[row(A,[]),row(A,[ROW],(3,1)),row(A,[[1,1,1,5,0,0,0,0,4]]),row(A,[[1,1,1,5,True,0,0,0,4]]),row(A,[[1,1,1,5,8,0,0,0,6]]),row(A,[[1,1,1,999,8,0,0,0,4]]),row(A,[[1,1,1,5,8,0,1,0,4]])]
        for fault in faults:
            with self.subTest(fault=fault):
                got=reduce([fault,peer]);self.assertEqual(got['status'],'partial');self.assertEqual(got['mapped_missing'],1);self.assertEqual(got['unattributed_missing'],1);self.assertEqual([x['file'] for x in got['files']],[PEER])
        got=reduce([row(A,[ROW]),row(A,[ROW]),peer]);self.assertEqual(got['unattributed_by_reason'],{'missing_or_duplicate_export_file':1})
        got=reduce([row(A,[ROW]),peer],blobs={PEER:'2'*40});self.assertEqual(got['unattributed_by_reason'],{'unqualified_source':1})
        # Fully reconciled per-file rows with a single ambiguous physical span
        # retain the independent valid physical span, rather than invent a coordinate.
        valid=[2,3,2,6,0,2,0,0,4];bad=[1,1,1,5,8,0,1,0,4]
        got=reduce([row(A,[bad,valid],(4,2)),peer],strict((4,2)))
        self.assertEqual(got['mapped_missing'],2);self.assertEqual(got['unattributed_missing'],1)
        self.assertEqual(got['files'][0]['branches'],[[2,3,2,6,False,True,4]])
        got=reduce([row(A,[ROW,ROW],(4,2)),peer],strict((4,2)))
        self.assertEqual(got['mapped_missing'],1);self.assertEqual(got['unattributed_missing'],2)
    def test_exact_tracked_regular_sources_reject_changed_links_and_ancestors(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work).resolve();p=root/A;p.parent.mkdir(parents=True);p.write_bytes(SOURCE)
            subprocess.run(['git','-C',root,'init','-q'],check=True);subprocess.run(['git','-C',root,'add',A],check=True)
            subprocess.run(['git','-C',root,'-c','gc.auto=0','-c','maintenance.auto=false','-c','user.name=fixture','-c','user.email=fixture@example.invalid','commit','-qm','fixture'],check=True)
            rev=subprocess.check_output(['git','-C',root,'rev-parse','HEAD'],text=True).strip();blobs=B.tracked_blobs(root,rev);self.assertEqual(set(blobs),{A});self.assertEqual(B.tracked_source(root,A,blobs[A]),SOURCE)
            p.write_bytes(b'changed');self.assertRaises(ValueError,B.tracked_source,root,A,blobs[A]);p.write_bytes(SOURCE)
            link=root/'hard';link.hardlink_to(p);self.assertRaises(ValueError,B.tracked_source,root,A,blobs[A]);link.unlink()
            target=root/'other';target.write_bytes(SOURCE);p.unlink();p.symlink_to(target);self.assertRaises(OSError,B.tracked_source,root,A,blobs[A]);p.unlink();p.write_bytes(SOURCE)
            renamed=p.parent.with_name('renamed');p.parent.rename(renamed);p.parent.symlink_to(renamed,target_is_directory=True);self.assertRaises(OSError,B.tracked_source,root,A,blobs[A])
    def test_optional_capture_failure_never_exports_raw_error(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work).resolve();profile=root/'profile';profile.write_bytes(b'fixture profile');out=root/'map.json';report={'commit':'a'*40,'strict_first_party_without_separate_test_modules':{'branches':{'total':4,'hit':2}},'workspace_executables':3}
            with patch.object(B.subprocess,'run',side_effect=subprocess.CalledProcessError(1,['private-argument-DO_NOT_EXPORT'],stderr=b'private log')):
                B.capture(root,report,strict(),['fixture'],out,root,profile)
            got=json.loads(out.read_bytes());self.assertEqual(got['status'],'refused');self.assertEqual(got['unattributed_missing'],2);self.assertEqual(got['unattributed_by_reason'],{'export_unavailable':2});self.assertEqual(got['summary_sha256'],hashlib.sha256((json.dumps(report,indent=2)+'\n').encode()).hexdigest());self.assertEqual(got['workspace_executables'],3);self.assertNotIn('DO_NOT_EXPORT',out.read_text());self.assertNotIn(str(root),out.read_text())
    def test_changed_object_roster_refuses_before_export(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work).resolve();profile=root/'profile';profile.write_bytes(b'actual-profile');obj=root/'object';obj.write_bytes(b'old-object');roster=B.roster_state(profile,[obj]);obj.write_bytes(b'new-object')
            report={'commit':'a'*40,'strict_first_party_without_separate_test_modules':{'branches':{'total':4,'hit':2}},'workspace_executables':1};out=root/'map.json'
            with patch.object(B.subprocess,'run') as command:
                B.capture(root,report,strict(),['fixture'],out,root,profile,[obj],roster)
                command.assert_not_called()
            got=json.loads(out.read_bytes());self.assertEqual(got['status'],'refused');self.assertEqual(got['unattributed_by_reason'],{'roster_unavailable':2});self.assertIsNone(got['roster_identity_sha256'])
    def test_summary_is_saved_before_optional_failure(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);pr=root/'profiles';pr.mkdir();(pr/'one.profraw').write_bytes(b'fixture');report={'strict_first_party_without_separate_test_modules':{'branches':{'hit':2,'total':4}},'groups':{},'commit':'a'*40};events=[]
            def failed(*args):
                self.assertEqual(events,[('summary',report)]);events.append(('optional',None));raise OSError('DO_NOT_EXPORT')
            with patch.object(C,'llvm_dir',return_value=root),patch.object(C.subprocess,'run'),patch.object(C,'workspace_artifacts',return_value=['fixture']),patch.object(C,'cmd',return_value=json.dumps({'data':[{'files':[]}]})),patch.object(C,'coverage_summary',return_value=(report,strict())),patch.object(B,'capture',side_effect=failed):
                got=C.summarize(root,root/'build',pr,root,branch_map=root/'map.json',summary_sink=lambda value:events.append(('summary',value)))
            self.assertIs(got,report);self.assertEqual(events,[('summary',report),('optional',None)])
    def test_actual_synthetic_bounded_export_and_profile_binding(self):
        # A tiny Python emitter substitutes only for LLVM in this synthetic test;
        # no actual coverage or branch coordinates from an analyzed app claimed.
        with tempfile.TemporaryDirectory() as work:
            root=Path(work).resolve();p=root/A;p.parent.mkdir(parents=True);p.write_bytes(SOURCE)
            subprocess.run(['git','-C',root,'init','-q'],check=True);subprocess.run(['git','-C',root,'add',A],check=True);subprocess.run(['git','-C',root,'-c','gc.auto=0','-c','maintenance.auto=false','-c','user.name=fixture','-c','user.email=fixture@example.invalid','commit','-qm','fixture'],check=True)
            rev=subprocess.check_output(['git','-C',root,'rev-parse','HEAD'],text=True).strip();profile=root/'merged';profile.write_bytes(b'synthetic');out=root/'receipt';counts={A:{'branches':{'total':2,'hit':1}}};report={'commit':rev,'strict_first_party_without_separate_test_modules':{'branches':{'total':2,'hit':1}},'workspace_executables':1};export={'data':[{'files':[{'filename':str(p),'summary':{'branches':{'count':2,'covered':1}},'branches':[ROW]}]}]};payload=json.dumps(export)+'\n'
            B.capture(root,report,counts,[sys.executable,'-c',f'import sys;sys.stdout.write({payload!r})'],out,root,profile)
            got=json.loads(out.read_bytes());self.assertEqual(got['status'],'mapped');self.assertEqual(got['mapped_missing'],1);self.assertEqual(got['llvm_export_sha256'],hashlib.sha256(payload.encode()).hexdigest());self.assertEqual(got['merged_profile_sha256'],hashlib.sha256(b'synthetic').hexdigest());self.assertNotIn(str(root),out.read_text())
