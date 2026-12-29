#!/usr/bin/env python3
"""Reproduce the pinned checkout-flow source-group discrepancy via actual stdio MCP."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import explore_probe as probe

SOURCES={
    'src/checkout.ts': "import { confirmCheckout } from './payment';\nexport function startCheckout(order: string) { return confirmCheckout(order); }\nexport function checkoutFlow(order: string) { return startCheckout(order); }\n",
    'src/payment.ts': "export function confirmCheckout(order: string) { return checkoutPayment(order); }\nexport function checkoutPayment(order: string) { return 'confirmed:' + order; }\n",
    'src/checkout.test.ts': "import { checkoutFlow } from './checkout';\nexport function checkoutFlowTest() { return checkoutFlow('fixture'); }\nexport function checkoutFlowSpec() { return checkoutFlowTest(); }\n",
    'src/widget.ts': "export function widget() { return 'unrelated'; }\n",
}
PROSE=('how does the checkout flow work','checkout flow')
TEST='src/checkout.test.ts'
EXPECTED=['src/checkout.ts','src/payment.ts']


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--upstream',type=Path,required=True); p.add_argument('--binary',type=Path,required=True)
    p.add_argument('--output',type=Path,required=True); p.add_argument('--require-parity',action='store_true')
    a=p.parse_args();up=a.upstream.resolve();binary=a.binary.resolve()
    assert subprocess.check_output(['git','-C',str(up),'rev-parse','HEAD'],text=True).strip()==probe.PIN
    probe.QUERIES=[('prose',q,'src/payment.ts','confirmCheckout') for q in PROSE]+[
        ('test','checkout flow tests',TEST,'checkoutFlowTest'),('named-test','checkoutFlowTest',TEST,'checkoutFlowTest'),
        ('test-file','checkout.test.ts',TEST,'checkoutFlowTest'),('named','startCheckout','src/checkout.ts','startCheckout')]
    result={}
    with tempfile.TemporaryDirectory() as work:
        d=Path(work)
        for engine in ('upstream','native'):
            root=d/engine; root.mkdir();home=d/(engine+'-home');home.mkdir()
            for path,source in SOURCES.items():
                f=root/path; f.parent.mkdir(parents=True,exist_ok=True); f.write_text(source)
            env=dict(os.environ,HOME=str(home),XDG_CONFIG_HOME=str(home),SPANNERCG_KERNEL='0',SPANNERCG_NO_DAEMON='1',SPANNERCG_NO_WATCH='1',SPANNERCG_WORKERS='2',SPANNERCG_MCP_TOOLS='explore')
            if engine=='upstream':
                cli=['node',str(up/'dist/bin/codegraph.js')]; index=cli+['index',root,'--quiet','--store-source']; serve=cli+['serve','--mcp','--no-watch','--path',root]
            else:
                cli=[binary,'--db',d/'native.sqlite','--repo','sample']; index=cli+['index',root,'--store-source']; serve=cli+['serve','--mcp']
            subprocess.run(index,cwd=root,env=env,check=True,capture_output=True,timeout=240)
            result[engine]=probe.rpc(serve,env,root,engine=='native')
            if engine=='native': result['native_markdown']=probe.rpc(serve+['--response-format','markdown'],env,root,False)
    a.output.write_text(json.dumps({'upstream_revision':probe.PIN,'results':result},indent=2)+'\n')
    if a.require_parity:
        for engine in ('upstream','native','native_markdown'):
            for row in result[engine][:2]:
                assert [g['path'] for g in row['ordered_source_groups']]==EXPECTED,(engine,row)
                assert row['source_contains_expected_symbol_in_expected_file'],(engine,row)
            assert result[engine][2]['source_contains_expected_symbol_in_expected_file'],engine
        for row in result['native'][3:5]:
            assert row['source_contains_expected_symbol_in_expected_file'],row
    print({engine:[(row['query'],[g['path'] for g in row['ordered_source_groups']]) for row in rows] for engine,rows in result.items()})

if __name__=='__main__': main()
