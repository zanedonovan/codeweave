"""Synthetic role/checkpoint and source pin tests; no actual parity measurements."""
import tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import preparse_utility_shards as S
import extraction_shards as E
import source_utility_shards as U
import fresh_runtime_matrix as F
import library_probe as L
class PreparseUtilityProfiles(unittest.TestCase):
    def test_exact_profiles_and_existing_library_role(self):
        p=S.profiles()
        self.assertEqual([x['count'] for x in p.values()],[18,14,13,11])
        keys={(f,n) for v in p.values() for f,ls in v['sites'].items() for n in ls}
        self.assertEqual(len(keys),56)
        for family in (E.profiles(),U.profiles(),{k:v for k,v in F.PROFILES.items() if k not in p and 'sites' in v}):
            self.assertFalse(keys & {(f,n) for v in family.values() for f,ls in v['sites'].items() for n in ls})
        for name in p:
            self.assertTrue(F.is_preparse(name));self.assertTrue(F.is_probe(name))
            self.assertFalse(F.is_utility(name));self.assertFalse(F.is_extraction(name))
            self.assertEqual(F.binding_key(name),'subject')
            self.assertEqual(F.binding_hash(name,{'scope':L.SCOPE,'probe_sha256':'5'*64}),'5'*64)
            for bad in ({'member_sha256':'5'*64},{'scope':'candidate-core-query-probe','probe_sha256':'5'*64},{'scope':'candidate-route-probe','probe_sha256':'5'*64},{'scope':L.SCOPE,'probe_sha256':'5'*64,'member_sha256':'6'*64}):
                with self.assertRaises((ValueError,KeyError)):F.binding_hash(name,bad)
        bad=dict(S.SHARDS);bad['cpp-normalizer-utilities']=bad['c-preparse-utilities']
        with patch.object(S,'SHARDS',bad),self.assertRaises(ValueError):S.profiles()
    def test_independent_checkpoint_keeps_previous_and_later(self):
        prior={('already-paired',1):{'native_raw':'passed'}}
        selected=S.profiles();second=list(selected)[1]
        accepted={('synthetic-later',2):{'native_raw':'failed'}}
        checkpoints=[]
        def measure(profile,*args):
            if profile!=second:raise ValueError('synthetic refusal')
            return {'profile':profile,'status':'complete'}
        def validate(bundle,**kwargs):
            if bundle['status']!='complete':raise ValueError('synthetic unqualified')
            return accepted,{}
        with patch.object(F,'measure',side_effect=measure),patch.object(F,'validate',side_effect=validate):
            observed,bundles=F.collect_preparse(None,None,{}, {}, {}, prior,checkpoint=lambda o,b:checkpoints.append((dict(o),tuple(b))))
        self.assertEqual(observed,prior|accepted)
        self.assertEqual(set(bundles),set(selected))
        self.assertEqual(len(checkpoints),4)
        self.assertEqual(checkpoints[0][0],prior)
        self.assertTrue(all(o==prior|accepted for o,_ in checkpoints[1:]))
    def test_reject_wrong_source_before_node_execution(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);d=root/'__tests__';d.mkdir();(d/'extraction.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.utility_audit('c-preparse-utilities',root,Path('/nonexistent/node'))
    def test_native_source_fallback_refused(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);up=root/'up';up.mkdir();(up/'src').mkdir();native=root/'native';native.mkdir()
            self.assertEqual(F.source_inventory('native',native,up),{'native_source_absent':True})
            (native/'src').symlink_to(up/'src')
            with self.assertRaises(ValueError):F.source_inventory('native',native,up)
