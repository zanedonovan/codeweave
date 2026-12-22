#!/usr/bin/env python3
"""Real published SQLite graphs: a setup import vs an ordinary script vs an absent or duplicate binding."""
import argparse, json,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__);p.add_argument('binary',type=Path);a=p.parse_args();binary=a.binary.resolve()
with tempfile.TemporaryDirectory() as d:
    w=Path(d);db=w/'graph.sqlite';root=w/'tree';root.mkdir();(root/'ghost').mkdir()
    (root/'Child.vue').write_text('<template><div/></template>\n');(root/'ghost/Child.vue').write_text('<template><div/></template>\n')
    def run(*args):
        return json.loads(subprocess.check_output([binary,'--db',db,'--repo','templates',*args]))
    results={}
    for name,prefix in [('visible',"<script setup>import Child from './Child.vue'</script>"),('ordinary',"<script>import Child from './Child.vue'</script>"),('unbound','')]:
        (root/'App.vue').write_text(prefix+'\n<template><Child/></template>\n')
        run('index',root)
        data=run('callees','App')
        target={n['id']:(n['name'],n['filePath']) for n in data['nodes']}
        links=[(target[e['to']['id']],e['kind'],e['provenance']) for e in data['edges'] if e['from']['id']==data['root']['id'] and e['to']['id'] in target]
        if name=='visible':
            assert links==[(('Child','Child.vue'),'references','heuristic')],links
        else: assert not links,(name,links)
        results[name]=links
    print(json.dumps(results,indent=2))
