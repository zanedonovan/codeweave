import tempfile,unittest
from pathlib import Path
from unittest.mock import patch
import source_utility_shards as S
import extraction_shards as E
import route_shards as R
import fresh_runtime_matrix as F
import library_probe as L
class SourceUtilityProfiles(unittest.TestCase):
    def test_exact_profiles_and_portable_library_role(self):
        p=S.profiles()
        self.assertEqual([x['count'] for x in p.values()],[34,17])
        keys={(f,n) for v in p.values() for f,ls in v['sites'].items() for n in ls}
        self.assertEqual(len(keys),51)
        for family in (E.profiles(),R.profiles()):
            self.assertFalse(keys & {(f,n) for v in family.values() for f,ls in v['sites'].items() for n in ls})
        for name in p:
            self.assertTrue(F.is_utility(name));self.assertTrue(F.is_probe(name))
            self.assertFalse(F.is_route(name));self.assertFalse(F.is_extraction(name))
            self.assertEqual(F.binding_key(name),'subject')
            self.assertEqual(F.copy_key(name),'copied_probe_sha256')
            self.assertEqual(F.binding_hash(name,{'scope':L.SCOPE,'probe_sha256':'5'*64}),'5'*64)
            with self.assertRaises((ValueError,KeyError)):F.binding_hash(name,{'member_sha256':'5'*64})
            with self.assertRaises(ValueError):F.binding_hash(name,{'scope':'candidate-route-probe','probe_sha256':'5'*64})
            with self.assertRaises(ValueError):F.binding_hash(name,{'scope':L.SCOPE,'probe_sha256':'5'*64,'member_sha256':'6'*64})
        bad=dict(S.SHARDS);bad['source-comment-mask']=bad['swift-objc-spellings']
        with patch.object(S,'SHARDS',bad),self.assertRaises(ValueError):S.profiles()
    def test_native_fallback_and_source_pin_refuse(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work);up=root/'up';up.mkdir();(up/'src').mkdir();native=root/'native';native.mkdir()
            self.assertEqual(F.source_inventory('native',native,up),{'native_source_absent':True})
            (native/'src').symlink_to(up/'src')
            with self.assertRaises(ValueError):F.source_inventory('native',native,up)
            (up/'__tests__').mkdir();(up/'__tests__'/'swift-objc-bridge.test.ts').write_text('unreviewed')
            with self.assertRaises(ValueError):F.utility_audit('swift-objc-spellings',up,Path('/nonexistent/node'))
    def test_independent_utility_checkpoint_keeps_previous_pairs(self):
        prior={('already-paired',1):{'native_raw':'passed'}}
        checkpoints=[]
        def run_rejected(profile,*args):
            self.assertTrue(F.is_utility(profile))
            raise ValueError('synthetic utility rejected')
        with patch.object(F,'measure',side_effect=run_rejected),patch.object(F,'validate',side_effect=ValueError('unqualified')):
            observed,bundles=F.collect_utility(None,None,{}, {}, {}, prior,checkpoint=lambda o,b:checkpoints.append((dict(o),tuple(b))))
        self.assertEqual(observed,prior)
        self.assertEqual(set(bundles),set(S.profiles()))
        self.assertEqual(len(checkpoints),2)
        self.assertTrue(all(o==prior for o,_ in checkpoints))
        self.assertTrue(all(b['status']=='rejected' and 'qualification_error' in b for b in bundles.values()))
