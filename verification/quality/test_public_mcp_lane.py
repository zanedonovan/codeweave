"""Pure synthetic controls; no product or hosted observation here."""
import copy,json,unittest
from pathlib import Path
import public_mcp_lane as L
import public_mcp_profiles as P
class PublicMcp(unittest.TestCase):
    def row(self):
        title='synthetic title'
        case={'file':'node-file-view.test.ts','line':66,'title':title,'expect_sites':5}
        root=Path('/tmp/candidate/native')
        db=str(root/'temp/public-mcp-db-1/index.sqlite');src=str(root/'temp/fixture')
        prefix=['--db',db,'--repo','controlled'];rev='cg1-ast:'+'b'*64
        source={'a.ts':'a'*64};held={'repo':[{'revision':rev}],'files':source}
        pub={'repo':'controlled','revision':rev,'published':True}
        sent=[{'jsonrpc':'2.0','id':1,'method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'public-navigation-replay','version':'1'}}},
              {'jsonrpc':'2.0','method':'notifications/initialized'},
              {'jsonrpc':'2.0','id':2,'method':'tools/list','params':{}},
              {'jsonrpc':'2.0','id':3,'method':'tools/call','params':{'name':'spannercg_node','arguments':{'file':'b.ts'}}}]
        payload=json.dumps({'repo':'controlled','revision':rev,'found':False})
        results=[{'protocolVersion':'2025-11-25'},{'tools':[{'name':'spannercg_node'}]},{'content':[{'type':'text','text':payload}]}]
        rx=[json.dumps({'jsonrpc':'2.0','id':i,'result':r}) for i,r in enumerate(results,1)]
        row=dict(title=title,pid=123,executable=str(root.parent/'codeweave'),sourceRoot=src,db=db,source=source,publication={'argv':[*prefix,'--json','index',src],'stdout':json.dumps(pub),'stderr':'','rc':0,'value':pub},
          revision=rev,persistedBefore=copy.deepcopy(held),persistedAfter=copy.deepcopy(held),archiveArgs=[*prefix,'serve','--mcp','--tools','all'],
          sent=sent,received=rx,stderr='',stdoutBytes=sum(len(t.encode())+1 for t in rx),stderrBytes=0,rc=0,response_sha256=L.sha(payload))
        return root,case,row
    def parse(self,root,case,row):
        return L.trace((json.dumps(row)+'\n').encode(),[case],root)
    def test_exact_trace_and_wrong_scope(self):
        root,case,row=self.row()
        self.assertEqual(self.parse(root,case,row)[case['title']],row)
        for key,value in [('rc',1),('db','/outside/index.sqlite'),('stdoutBytes',row['stdoutBytes']+1),('response_sha256','0'*64)]:
            with self.subTest(key=key):
                bad=copy.deepcopy(row);bad[key]=value
                with self.assertRaises((ValueError,KeyError)):self.parse(root,case,bad)
    def test_request_and_revision_are_bound(self):
        root,case,row=self.row()
        bad=copy.deepcopy(row);bad['sent'][3]['params']['arguments']={'file':'decoy.ts'}
        with self.assertRaises(ValueError):self.parse(root,case,bad)
        bad=copy.deepcopy(row);bad['persistedAfter']['repo'][0]['revision']='foreign'
        with self.assertRaises(ValueError):self.parse(root,case,bad)
    def test_no_vacuous_green_and_helper_only(self):
        ref={'observed_body_assertion_calls':1,'status':'passed'}
        self.assertIsNotNone(L.qualification({'file':'explore-blast-radius.test.ts','line':117},ref,ref,{}))
        self.assertIsNotNone(L.qualification({'file':'explore-nl-stopword-collision.test.ts','line':109},ref,dict(ref,observed_body_assertion_calls=0),{}))
        self.assertIsNone(L.qualification({'file':'node-file-view.test.ts','line':66},ref,ref,{}))
        self.assertIsNotNone(L.qualification({'file':'node-file-view.test.ts','line':66},ref,ref,None))
