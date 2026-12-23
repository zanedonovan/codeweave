import copy
import unittest
from pathlib import Path
from unittest.mock import patch
import phase24_cohorts as c

class Accounting(unittest.TestCase):
    def test_exact_pinned_source_population(self):
        up=c.ROOT.parent/'upstream'
        rows=[];sites=set();helpers=0
        for p in c.SITES:
            sel,_,h=c.select(p,up);helpers+=h
            seen={(x['file'],x['line'])for x in sel.values()}
            self.assertFalse(seen&sites);sites|=seen;rows+=sel.values()
        self.assertEqual((len(sites),len(rows),helpers),(98,108,15))
        self.assertEqual(sum({(r['file'],r['line']):r['expect_sites']for r in rows}.values()),317)
    def test_unavailable_not_credited(self):
        sel,_,_=c.select('extract',c.ROOT.parent/'upstream')
        skip=[dict(file=s['file'],title=s['title'],status='skipped',observed_assertions=0,failure=None)for s in sel.values()]
        diag=[dict(x,status='passed',observed_assertions=1)for x in skip]
        rep=dict(original_conditional_raw_eligible=31,original_conditional_raw_measured=0,rows=dict(gated_unchanged=skip,import_only_patch=diag,rust_vs_real_wasm=diag))
        counts,rows=c.original_unavailable(rep,sel)
        self.assertEqual(counts,{'paired':0,'unavailable_original':31})
        self.assertTrue(all(x['native'] is None for x in rows))
        bad=copy.deepcopy(rep);bad['rows']['gated_unchanged'][0]['status']='passed';bad['rows']['gated_unchanged'][0]['observed_assertions']=1
        with self.assertRaises((ValueError,AssertionError)):c.original_unavailable(bad,sel)
    def test_reference_only_native_cannot_be_promoted(self):
        sel,_,_=c.select('index',c.ROOT.parent/'upstream')
        rows=[]
        for r in sel.values():
            site=r['file'],r['line']
            reason='explicit original-only API' if site in c.REF_ONLY_INDEX else None
            rows.append(dict(**r,reference=dict(status='passed'),rust=dict(status='reference-only',reason=reason)if reason else dict(status='passed'),native_exclusion=reason))
        counts,out=c.observe('index',rows,sel)
        self.assertEqual((counts['paired'],counts['reference_only']),(9,11))
        bad=copy.deepcopy(rows);next(x for x in bad if x['native_exclusion'])['rust']={'status':'passed'}
        with self.assertRaises((ValueError,AssertionError)):c.observe('index',bad,sel)
    def test_no_native_prefetch_or_callback_credit(self):
        sel,_,_=c.select('store',c.ROOT.parent/'upstream')
        rows=[]
        for r in sel.values():
            site=r['file'],r['line'];reason='no native callback ABI'if site in c.REF_ONLY_STORE else None
            rows.append(dict(**r,reference=dict(status='passed',assertion_calls=1),rust=dict(status='failed',assertion_calls=0,failure='actual unsupported')if reason else dict(status='passed',assertion_calls=1),native_exclusion=reason))
        counts,out=c.observe('store',rows,sel)
        self.assertEqual((counts['paired'],counts['reference_only']),(17,2))
        self.assertEqual(sum(r.get('observed_unsupported_native',{}).get('status')=='failed' for r in out),2)
        bad=copy.deepcopy(rows);next(x for x in bad if x['native_exclusion'])['rust']={'status':'passed','assertion_calls':1}
        with self.assertRaises((ValueError,AssertionError)):c.observe('store',bad,sel)
    def test_mcp_assertion_gate_and_distinct_retention(self):
        sel,_,_=c.select('mcp',c.ROOT.parent/'upstream')
        passed=dict(status='passed',asserted=True,observed_assertion_calls=1)
        rows=[dict(**r,reference=passed,rust=None if (r['file'],r['line'])in c.REF_ONLY_MCP else passed,retained=None if (r['file'],r['line'])in c.REF_ONLY_MCP else passed,unpaired_reason='original-only' if (r['file'],r['line'])in c.REF_ONLY_MCP else None)for r in sel.values()]
        counts,_=c.observe('mcp',rows,sel);self.assertEqual((counts['paired'],counts['reference_only']),(9,10))
        bad=copy.deepcopy(rows);next(x for x in bad if x['rust'])['retained']=None
        with self.assertRaises((ValueError,AssertionError)):c.observe('mcp',bad,sel)

if __name__=='__main__':unittest.main()
