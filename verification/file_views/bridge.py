#!/usr/bin/env python3
"""Use native MCP public surface. Preserve raw content, not an adapted display string."""
import json,os,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'query_explore'))
from explore_public import client
if __name__=='__main__':
    binary,db,root,tool=sys.argv[1:];assert tool=='spannercg_node'
    with client(binary,db,'r',root,{**os.environ,'SPANNERCG_MCP_TOOLS':'node'}) as call:
        text,_=call('node',True,**json.load(sys.stdin));print(json.dumps({'content':[{'type':'text','text':text}]}))
