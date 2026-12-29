import unittest
from explore_probe import ordered_json_groups, ordered_markdown_groups, group_metrics

class ProbeGroups(unittest.TestCase):
    def test_decoy_and_order(self):
        body='''**`src/z.ts`**
```ts
function marker() {}
**`src/hidden.ts`**
```
**`src/a.ts`**
```ts
function unrelated() {}
```
'''
        metrics=group_metrics(ordered_markdown_groups(body),'src/a.ts','marker')
        self.assertEqual([x['path'] for x in metrics['ordered_displayed_groups']],['src/z.ts','src/a.ts'])
        self.assertFalse(metrics['source_contains_expected_symbol_in_expected_file'])
        self.assertTrue(group_metrics(ordered_markdown_groups(body),'src/z.ts','marker')['source_contains_expected_symbol_in_expected_file'])

    def test_repo_identity_and_node_order(self):
        nodes=[{'repo':'a','filePath':'z.ts','code':{'text':'marker'}},{'repo':'b','filePath':'z.ts'},{'repo':'a','filePath':'a.ts'},{'repo':'a','filePath':'z.ts'}]
        metrics=group_metrics(ordered_json_groups(nodes),'z.ts','marker')
        self.assertEqual(metrics['ordered_displayed_groups'],[{'repo':'a','path':'z.ts'},{'repo':'b','path':'z.ts'},{'repo':'a','path':'a.ts'}])
        self.assertEqual(metrics['ordered_source_groups'],[{'repo':'a','path':'z.ts'}])
        self.assertFalse(group_metrics(ordered_json_groups(nodes),'z.ts','marker','b')['source_contains_expected_symbol_in_expected_file'])

    def test_metadata_only_markdown_group(self):
        text='Indexed symbols without displayed source: `src/x.ts` (repo `r` at `v`)\n'
        self.assertEqual(group_metrics(ordered_markdown_groups(text),'src/x.ts','marker')['ordered_displayed_groups'],[{'repo':'r','path':'src/x.ts'}])
        self.assertEqual(group_metrics(ordered_markdown_groups(text),'src/x.ts','marker')['ordered_source_groups'],[])

if __name__=='__main__':unittest.main()
