"""Synthetic parser/custody controls; not product coverage evidence."""
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

QUALITY=Path(__file__).resolve().parents[1]/'verification/quality'
sys.path.insert(0,str(QUALITY))
import lcov_gaps as L
from branch_coordinates import roster_state,tracked_blobs
SPEC=importlib.util.spec_from_file_location('coverage_lcov_control',QUALITY/'coverage.py')
C=importlib.util.module_from_spec(SPEC);SPEC.loader.exec_module(C)

ROOT=Path('/fixture')
A='crates/core/src/a.rs';B='crates/core/src/b.rs'
SOURCE=b'if a {\n  b();\n}\n'
ROWS=b'DA:1,4\nDA:2,0\nLF:2\nLH:1\nBRDA:1,0,0,4\nBRDA:1,0,1,0\nBRDA:1,1,0,-\nBRDA:1,1,1,8\nBRF:4\nBRH:2\n'
def official(paths=(A,B)):
    strict={p:{'lines':{'total':2,'hit':1},'branches':{'total':4,'hit':2}} for p in paths}
    report={'commit':'a'*40,'per_file':strict,
            'strict_first_party_without_separate_test_modules':{
                  dim:{key:sum(row[dim][key] for row in strict.values()) for key in ('total','hit')} for dim in L.DIMENSIONS},
            'workspace_executables':1}
    return report,strict
def record(path,rows=ROWS):
    return b'SF:'+str(ROOT/path).encode()+b'\n'+rows+b'end_of_record\n'
def reduce(raw,source_errors=None,paths=(A,B)):
    report,strict=official(paths);counts=L.official_counts(report,strict)
    sources={p:((hashlib.sha256(SOURCE).hexdigest(),3),None) for p in paths}
    sources.update(source_errors or {})
    return L.reduce_export(ROOT,'a'*40,counts,io.BytesIO(raw),sources)


class LcovGaps(unittest.TestCase):
    def assert_partition(self,result,dim,mapped,missing,reason=None):
        d=result['dimensions'][dim]
        self.assertEqual(d['mapped_missing'],mapped)
        self.assertEqual(d['unattributed_missing'],missing)
        self.assertEqual(mapped+missing,d['official']['total']-d['official']['hit'])
        if reason:self.assertEqual(d['unattributed_by_reason'],{reason:missing})

    def test_exact_independent_line_and_branch_grouping_without_raw_labels(self):
        raw=record(A)+record(B)+b'SF:/private/DO_NOT_EXPORT.rs\nFN:1,DO_NOT_EXPORT_TEXT\nend_of_record\n'
        got=reduce(raw)
        self.assertEqual(got['status'],'mapped')
        self.assert_partition(got,'lines',2,0);self.assert_partition(got,'branches',4,0)
        self.assertEqual(got['dimensions']['lines']['files'][0]['locations'],[2])
        self.assertEqual(got['dimensions']['branches']['files'][0]['locations'],[[1,2]])
        self.assertEqual(got['dimensions']['lines']['files'][0]['source_sha256'],hashlib.sha256(SOURCE).hexdigest())
        text=json.dumps(got)
        for hidden in ('DO_NOT_EXPORT','/fixture','b();','BRDA:','true_hit','false_hit'):
            self.assertNotIn(hidden,text)
    def test_pinned_actual_witness_count_disagreement_and_macro(self):
        # Numeric rows from the pinned LLVM 23.1.5 witness; absolute SF
        # labels replaced by fixed relative fixture labels for test portability.
        paths=tuple('crates/demo/src/'+p for p in ('generic.rs','macro_case.rs','main.rs'))
        values=[((6,5),(2,1)),((3,3),(2,1)),((24,17),(6,2))]
        counts={p:dict(zip(L.DIMENSIONS,v)) for p,v in zip(paths,values)}
        generic=b'FNF:1\nFNH:1\nDA:2,2\nDA:3,2\nDA:4,2\nDA:5,1\nDA:7,1\nDA:9,2\nBRDA:4,0,0,1\nBRDA:4,0,1,1\nBRF:2\nBRH:1\nLF:6\nLH:5\n'
        macro=b'FNF:1\nFNH:1\nDA:12,1\nDA:13,1\nDA:14,1\nBRDA:13,0,0,1\nBRDA:13,0,1,0\nBRF:2\nBRH:1\nLF:3\nLH:3\n'
        main=b'FNF:4\nFNH:3\n'+b''.join(f'DA:{n},{int(n not in (9,16,23,24,25,27,29))}\n'.encode() for n in (5,6,7,9,11,14,15,16,18,20,23,24,25,27,29,31,32,33,34,35,36,37,38,39))+b'BRDA:6,0,0,1\nBRDA:6,0,1,0\nBRDA:15,0,0,0\nBRDA:15,0,1,1\nBRDA:24,0,0,-\nBRDA:24,0,1,-\nBRF:6\nBRH:2\nLF:24\nLH:17\n'
        sources={path:(('a'*64,lines),None) for path,lines in zip(paths,(9,14,39))}
        got=L.reduce_export(ROOT,'a'*40,counts,io.BytesIO(b''.join(record(p,r) for p,r in zip(paths,(generic,macro,main)))),sources)
        self.assert_partition(got,'lines',7,1,'data_hit_count_mismatch')
        self.assert_partition(got,'branches',5,1,'data_hit_count_mismatch')
        for dim in L.DIMENSIONS:
            self.assertEqual([(x['file'],x['missing'],x['reason']) for x in got['dimensions'][dim]['unattributed_files']],[(paths[0],1,'data_hit_count_mismatch')])
        self.assertEqual(got['dimensions']['lines']['files'][0]['locations'],[9,16,23,24,25,27,29])
        self.assertEqual([x['locations'] for x in got['dimensions']['branches']['files']],[[[13,1]],[[6,1],[15,1],[24,2]]])
    def test_branch_mismatch_withholds_only_branch_dimension(self):
        faults=[
            (ROWS.replace(b'BRF:4',b'BRF:5'),'record_total_mismatch'),
            (ROWS.replace(b'BRH:2',b'BRH:3'),'record_hit_mismatch'),
            (ROWS.replace(b'BRDA:1,1,1,8\n',b''),'data_row_count_mismatch'),
            (ROWS.replace(b'BRDA:1,1,1,8',b'BRDA:1,1,1,0'),'data_hit_count_mismatch'),
            (ROWS.replace(b'BRDA:1,1,1,8',b'BRDA:1,1,0,8'),'duplicate_data_identity'),
            (ROWS.replace(b'BRDA:1,1,1,8',b'BRDA:1,1,1,garbage'),'invalid_data_row'),
            (ROWS.replace(b'BRDA:1,1,1,8',b'BRDA:4,1,1,8'),'line_outside_source'),
            (ROWS.replace(b'BRH:2\n',b''),'missing_record_total'),
            (ROWS+b'BRH:2\n','duplicate_record_total'),
        ]
        for data,reason in faults:
            with self.subTest(reason=reason):
                got=reduce(record(A,data)+record(B))
                self.assert_partition(got,'lines',2,0)
                self.assert_partition(got,'branches',2,2,reason)
                self.assertEqual([x['file'] for x in got['dimensions']['branches']['files']],[B])
    def test_line_mismatch_does_not_invalidate_reconciled_branches(self):
        faults=[
            (ROWS.replace(b'LF:2',b'LF:3'),'record_total_mismatch'),
            (ROWS.replace(b'LH:1',b'LH:0'),'record_hit_mismatch'),
            (ROWS.replace(b'DA:2,0\n',b''),'data_row_count_mismatch'),
            (ROWS.replace(b'DA:2,0',b'DA:2,1'),'data_hit_count_mismatch'),
            (ROWS.replace(b'DA:2,0',b'DA:01,0'),'duplicate_data_identity'),
            (ROWS.replace(b'DA:2,0',b'DA:2,-'),'invalid_data_row'),
            (ROWS.replace(b'DA:2,0',b'DA:4,0'),'line_outside_source'),
            (ROWS.replace(b'LH:1\n',b''),'missing_record_total'),
            (ROWS+b'LH:1\n','duplicate_record_total'),
        ]
        for data,reason in faults:
            with self.subTest(reason=reason):
                got=reduce(record(A,data)+record(B))
                self.assert_partition(got,'lines',1,1,reason)
                self.assert_partition(got,'branches',4,0)
    def test_record_identity_source_errors_and_global_bounds(self):
        for raw,reason,errors in [(record(A)+record(A)+record(B),'duplicate_export_record',None),
                                  (record(B),'missing_export_record',None),
                                  (record(A)+record(B),'unqualified_source',{A:(None,'unqualified_source')})]:
            with self.subTest(reason=reason):
                got=reduce(raw,errors)
                self.assert_partition(got,'lines',1,1,reason)
                self.assert_partition(got,'branches',2,2,reason)
        for malformed in (record(A).replace(b'end_of_record\n',b''),b'end_of_record\n',
                          b'DA:1,0\n',record(A)[:-1],b'SF:/private\n'+record(A)):
            self.assertRaises(ValueError,reduce,malformed)
        with patch.object(L,'MAX_ROW_BYTES',16):
            self.assertRaises(ValueError,reduce,record(A))
        with patch.object(L,'MAX_RECORD_ROWS',3):
            got=reduce(record(A)+record(B))
            self.assert_partition(got,'lines',0,2,'record_row_limit')
            self.assert_partition(got,'branches',0,4,'record_row_limit')
    def test_official_counts_unchanged_and_malformed_rejected(self):
        report,strict=official();before=json.dumps(report)
        L.official_counts(report,strict)
        self.assertEqual(json.dumps(report),before)
        report['strict_first_party_without_separate_test_modules']['lines']['total']=999
        self.assertRaises(ValueError,L.official_counts,report,strict)
    def test_tracked_identity_before_after_and_capture_sanitization(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work).resolve();p=root/A;p.parent.mkdir(parents=True);p.write_bytes(SOURCE)
            subprocess.run(['git','-C',root,'init','-q'],check=True)
            subprocess.run(['git','-C',root,'add',A],check=True)
            subprocess.run(['git','-C',root,'-c','gc.auto=0','-c','maintenance.auto=false','-c','user.name=fixture','-c','user.email=fixture@example.invalid','commit','-qm','fixture'],check=True)
            revision=subprocess.check_output(['git','-C',root,'rev-parse','HEAD'],text=True).strip()
            profile=root/'merged';profile.write_bytes(b'fixture-profile')
            obj=root/'artifact';obj.write_bytes(b'fixture-object')
            roster=roster_state(profile,[obj]);profile_sha=L.profile_digest(profile)
            report,strict=official((A,));report['commit']=revision
            payload=b'SF:'+str(p).encode()+b'\n'+ROWS+b'end_of_record\n'
            output=root/'result'
            L.capture(root,report,strict,[sys.executable,'-c',f'import sys;sys.stdout.buffer.write({payload!r})'],output,root,profile,[obj],roster,profile_sha)
            got=json.loads(output.read_bytes())
            self.assertEqual(got['status'],'mapped')
            self.assertEqual(got['merged_profile_sha256'],profile_sha)
            self.assertEqual(got['summary_sha256'],hashlib.sha256((json.dumps(report,indent=2)+'\n').encode()).hexdigest())
            self.assertEqual(got['llvm_lcov_sha256'],hashlib.sha256(payload).hexdigest())
            self.assertNotIn(str(root),output.read_text())
            self.assertRaises(FileExistsError,L.capture,root,report,strict,[sys.executable,'-c','pass'],output,root,profile,[obj],roster,profile_sha)
            output2=root/'changed-source'
            producer=f'from pathlib import Path; import sys; Path({str(p)!r}).write_bytes(b"changed"); sys.stdout.buffer.write({payload!r})'
            L.capture(root,report,strict,[sys.executable,'-c',producer],output2,root,profile,[obj],roster,profile_sha)
            got=json.loads(output2.read_bytes())
            self.assertEqual(got['status'],'refused')
            self.assert_partition(got,'lines',0,1,'source_identity_changed')
            self.assert_partition(got,'branches',0,2,'source_identity_changed')
            p.write_bytes(SOURCE)
            L.capture(root,report,strict,[sys.executable,'-c','pass'],root/'wrong-profile',root,profile,[obj],roster,'0'*64)
            self.assert_partition(json.loads((root/'wrong-profile').read_bytes()),'lines',0,1,'roster_unavailable')
            obj.write_bytes(b'changed-object')
            with patch.object(L.subprocess,'run') as command:
                L.capture(root,report,strict,['DO_NOT_EXPORT'],root/'wrong-roster',root,profile,[obj],roster,profile_sha)
                command.assert_not_called()
            self.assertNotIn('DO_NOT_EXPORT',(root/'wrong-roster').read_text())
    def test_official_saved_and_v1_independent_before_optional_lcov_failure(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);pr=root/'profiles';pr.mkdir();(pr/'one.profraw').write_bytes(b'fixture')
            report,strict=official();events=[]
            def v1(*args):
                self.assertEqual(events,[('summary',report)]);events.append(('v1',None))
            def failed(*args):
                self.assertEqual(events,[('summary',report),('v1',None)])
                self.assertEqual(args[3][2:5],['--format=lcov','--skip-functions','--skip-expansions'])
                self.assertIn('--object',args[3]);events.append(('lcov',None))
                raise OSError('DO_NOT_EXPORT')
            import branch_coordinates as V1
            with patch.object(C,'llvm_dir',return_value=root),patch.object(C.subprocess,'run'),patch.object(C,'workspace_artifacts',return_value=['fixture1','fixture2']),patch.object(C,'cmd',return_value=json.dumps({'data':[{'files':[]}]})),patch.object(C,'coverage_summary',return_value=(report,strict)),patch.object(V1,'capture',side_effect=v1),patch.object(L,'capture',side_effect=failed):
                got=C.summarize(root,root/'build',pr,root,branch_map=root/'v1.json',lcov_map=root/'lcov.json',summary_sink=lambda value:events.append(('summary',value)))
            self.assertIs(got,report)
            self.assertEqual(events,[('summary',report),('v1',None),('lcov',None)])

if __name__=='__main__':unittest.main()
