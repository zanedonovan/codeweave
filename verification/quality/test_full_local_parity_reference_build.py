"""Synthetic reference-build receipt controls. Never execute another build."""
import copy
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import reference_build as R


class ReferenceBuild(unittest.TestCase):
    def setUp(self):
        self.up=Path('/tmp/reference-fixture');self.node=Path('/tmp/runtime/bin/node')
        self.stamp={'repository':'zanedonovan/codeweave','commit':'7'*40,'upstream':R.Q.PIN,'run_id':'9','run_attempt':'3'}
        self.inputs={'npm_path':'/tmp/runtime/lib/node_modules/npm/bin/npm-cli.js','upstream':[R.Q.PIN,R.UP_TREE]}
        self.dist={'bin/codegraph.js':{'sha256':R.LAUNCHER_SHA,'bytes':12,'mode':0o755}}
        self.receipt=dict(stamp=self.stamp,status='complete',cwd=str(self.up),initial_dist_absent=True,
                          input_before=self.inputs,input_after=self.inputs,dist_files=self.dist,
                          argv=[str(self.node),self.inputs['npm_path'],'run','build'],environment=R.build_env(self.node,Path('/tmp/build-fixture')),
                          ownership={'actual_rc':0,'timed_out':False,'ownership_verified':True,'owned_drain':True,'adopted':[],'leader_identity':{'pid':25,'start_ticks':123,'parent_pid':24}},
                          raw={k:{'sha256':R.Q.sha(b''),'base64':''} for k in ('stdout','stderr')})

    def validate(self,receipt):
        with patch.object(R,'inputs',return_value=self.inputs),patch.object(R,'dist_inventory',return_value=self.dist):
            return R.validate(receipt,self.up,self.node,self.stamp)

    def test_build_receipt_binds_fresh_output_and_owner(self):
        self.assertEqual(self.validate(self.receipt),R.Q.sha(R.F.canonical(self.receipt)))
        for mode in ('absent','stamp','cwd','input_before','input_after','argv','environment','rc','timed_out','adopted','owner','drain','identity','raw','dist','status'):
            x=copy.deepcopy(self.receipt)
            if mode=='absent':x['initial_dist_absent']=False
            elif mode=='stamp':x['stamp']['run_attempt']='4'
            elif mode=='cwd':x['cwd']='/tmp/other'
            elif mode in ('input_before','input_after'):x[mode]={'npm_path':'wrong'}
            elif mode=='argv':x['argv'][-1]='other'
            elif mode=='environment':x['environment']['npm_config_offline']='false'
            elif mode=='rc':x['ownership']['actual_rc']=1
            elif mode=='timed_out':x['ownership']['timed_out']=True
            elif mode=='adopted':x['ownership']['adopted']=[{'pid':1}]
            elif mode=='owner':x['ownership']['ownership_verified']=False
            elif mode=='drain':x['ownership']['owned_drain']=False
            elif mode=='identity':x['ownership']['leader_identity']['start_ticks']=0
            elif mode=='raw':x['raw']['stdout']['sha256']='0'*64
            elif mode=='dist':x['dist_files']['bin/codegraph.js']['sha256']='0'*64
            else:x['status']='rejected'
            with self.subTest(mode=mode),self.assertRaises(ValueError):self.validate(x)

    def test_complete_output_rejects_aliases_and_unrecorded_dirs(self):
        with tempfile.TemporaryDirectory() as work:
            root=Path(work)/'dist';root.mkdir();(root/'bin').mkdir();file=root/'bin/cli.js';file.write_bytes(b'original')
            self.assertEqual(set(R.regular_tree(root)),{'bin/cli.js'})
            alias=root/'alias';alias.symlink_to(file)
            with self.assertRaises(ValueError):R.regular_tree(root)
            alias.unlink();alias.hardlink_to(file)
            with self.assertRaises(ValueError):R.regular_tree(root)
            alias.unlink();alias.mkdir()
            with self.assertRaises(ValueError):R.regular_tree(root)

    def test_native_reference_fixture_layout_and_direct_launcher(self):
        with tempfile.TemporaryDirectory() as work:
            work=Path(work);up=work/'up';up.mkdir();(up/'dist').mkdir();ref=work/'reference';ref.mkdir();nat=work/'native';nat.mkdir()
            package=b'{}';launcher=(R.F.V/'project_config/launcher.cjs').read_bytes()
            for root in (ref,nat):(root/'package.json').write_bytes(package)
            (ref/'dist').symlink_to(up/'dist',target_is_directory=True)
            (nat/'dist/bin').mkdir(parents=True);(nat/'dist/bin/package.json').write_bytes(R.F.CONFIG_LAUNCHER_PACKAGE);(nat/'dist/bin/codegraph.js').write_bytes(launcher)
            with patch.dict(R.F.PACKAGE,{'package.json':R.Q.sha(package)}):
                self.assertEqual(R.F.config_fixture(ref,up,'reference')['reference_dist_link'],str(up/'dist'))
                self.assertEqual(R.F.config_fixture(nat,up,'native')['launcher_sha256'],R.Q.sha(launcher))
                (nat/'dist/bin/codegraph.js').write_bytes(b'changed')
                with self.assertRaises(ValueError):R.F.config_fixture(nat,up,'native')
                (ref/'dist').unlink();(ref/'dist').mkdir()
                with self.assertRaises(ValueError):R.F.config_fixture(ref,up,'reference')
