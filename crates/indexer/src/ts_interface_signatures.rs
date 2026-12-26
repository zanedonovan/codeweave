//! Publication-only TypeScript contract rows are invisible to every resolver
//! and compiler overlay. The canonical extraction cache retains source facts;
//! only the final un-covered source graph may expose the declaration.
use anyhow::{ensure, Result};
use cg_core::{Edge, GraphFile, Node};
use std::collections::BTreeSet;

pub(super) fn present(f: &GraphFile) -> bool {
    f.nodes.iter().any(Node::is_ts_interface_signature)
}

pub(super) struct Declarations {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

impl Declarations {
    pub(super) fn detach(f: &mut GraphFile) -> Result<Option<Self>> {
        let ids: BTreeSet<_> = f.nodes.iter().filter(|n| n.is_ts_interface_signature())
            .map(|n| n.id.clone()).collect();
        if ids.is_empty() { return Ok(None); }
        ensure!(!f.references.iter().any(|r| ids.contains(&r.from_node_id) || r.candidates.iter().any(|id| ids.contains(id))),
            "interface declaration-only node unexpectedly has a raw reference");
        let (nodes, ordinary): (Vec<_>,Vec<_>) = std::mem::take(&mut f.nodes).into_iter().partition(Node::is_ts_interface_signature);
        f.nodes = ordinary;
        ensure!(nodes.len()==ids.len(), "duplicate interface method declaration identity");
        let (edges, ordinary): (Vec<_>,Vec<_>) = std::mem::take(&mut f.edges).into_iter()
            .partition(|e| ids.contains(&e.source) || ids.contains(&e.target));
        f.edges = ordinary;
        ensure!(edges.len()==nodes.len(), "interface declaration containment is not unique");
        for node in &nodes {
            let owners: Vec<_> = edges.iter().filter(|e| e.target==node.id).collect();
            ensure!(owners.len()==1 && owners[0].kind=="contains" && !ids.contains(&owners[0].source),
                "interface declaration has non-containment graph evidence");
            ensure!(f.nodes.iter().filter(|n| n.id==owners[0].source && n.kind=="interface" && n.file_path==node.file_path).count()==1,
                "interface declaration is not attached to its exact source owner");
        }
        Ok(Some(Self {nodes,edges}))
    }

    /// The ordinary graph is already finalized. No declaration participates
    /// in ordinary, framework, or compiler resolution, even via a homonym.
    pub(super) fn publish(self, f: &mut GraphFile) -> Result<(usize,usize)> {
        for node in &self.nodes {
            ensure!(!f.nodes.iter().any(|n| n.id==node.id), "interface declaration identity collision");
        }
        for edge in &self.edges {
            ensure!(f.nodes.iter().filter(|n| n.id==edge.source && n.kind=="interface" && n.file_path==f.path).count()==1,
                "interface declaration source owner changed during indexing");
        }
        let count=(self.nodes.len(),self.edges.len());
        f.nodes.extend(self.nodes);
        f.edges.extend(self.edges);
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{overlay, wire::{Document,Index,Occurrence}, index, IndexOptions};
    use cg_core::Store;
    use prost::Message;
    use std::{collections::BTreeMap,fs};

    const SOURCE:&str="export type Payload = string;\nexport interface Contract { Payload(): void; read(): Payload; }\n";
    fn occurrence(line:usize, spelling:&str, last:bool, symbol:&str, roles:i32)->Occurrence {
        let text=SOURCE.lines().nth(line).unwrap();
        let col=if last {text.rfind(spelling)} else {text.find(spelling)}.unwrap();
        Occurrence {range:vec![line as i32,col as i32,(col+spelling.len()) as i32],symbol:symbol.into(),roles,..Default::default()}
    }

    #[test]
    fn actual_scip_overlay_keeps_old_definition_and_reference_owners() {
        let d=tempfile::tempdir().unwrap();
        let path="contract.ts";
        fs::write(d.path().join(path),SOURCE).unwrap();
        let mut store=Store::memory().unwrap();
        index(&mut store,d.path(),"r",&Default::default()).unwrap();
        let ordinary=store.snapshot("r").unwrap().unwrap();
        assert_eq!(ordinary.files[0].nodes.iter().filter(|n| n.is_ts_interface_signature()).count(),2);
        // Same named type alias and bodyless member: preserve the ordinary
        // raw type occurrence and exact ordinary reference target.
        let alias=ordinary.files[0].nodes.iter().find(|n| n.kind=="type_alias" && n.name=="Payload").unwrap();
        let owner=ordinary.files[0].nodes.iter().find(|n| n.kind=="interface" && n.name=="Contract").unwrap();
        let raw=cg_extract::extract_raw(path,SOURCE,"typescript").unwrap();
        let matching:Vec<_>=raw.references.iter().filter(|r|r.from_node_id==owner.id && r.reference_name=="Payload").collect();
        // The raw walker may observe the same return annotation twice. Require
        // the one exact source site, not a fictional raw row cardinality.
        let expected_column=SOURCE.lines().nth(1).unwrap().rfind("Payload").unwrap() as u32;
        let sites:BTreeSet<_>=matching.iter().map(|r|(r.line,r.column,r.reference_kind.as_str())).collect();
        assert_eq!(sites,BTreeSet::from([(2,expected_column,"references")]));
        let edges:Vec<_>=ordinary.files[0].edges.iter().filter(|e|e.source==owner.id && e.target==alias.id && e.kind=="references"
            && e.line==Some(2) && e.column==Some(expected_column) && e.metadata["basis"]=="same-file").collect();
        assert_eq!(edges.len(),1);

        let alias_symbol="scip-typescript npm fixture 1 contract.ts/Payload#";
        let owner_symbol="scip-typescript npm fixture 1 contract.ts/Contract#";
        let method_symbol="scip-typescript npm fixture 1 contract.ts/Contract#read().";
        let doc=Document {path:path.into(),text:SOURCE.into(),encoding:1,occurrences:vec![
            occurrence(0,"Payload",false,alias_symbol,1),
            occurrence(1,"Contract",false,owner_symbol,1),
            occurrence(1,"read",false,method_symbol,1),
            occurrence(1,"Payload",true,alias_symbol,0),
        ],..Default::default()};
        let artifact=d.path().join("compiler.scip");
        fs::write(&artifact,Index{docs:vec![doc.clone()]}.encode_to_vec()).unwrap();

        // Independent pre-feature oracle: the untouched pure walker and exact
        // existing canonical duplicate normalization on this unique-node fixture.
        // Match native decoding's first identical serialized edge/reference rule;
        // never compare a noncanonical raw multiset to published cardinality.
        let mut expected=raw;
        let ids:BTreeSet<_>=expected.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids.len(),expected.nodes.len(),"fixture must not require node collision rewriting");
        let mut edge_keys=BTreeSet::new();
        expected.edges.retain(|e|edge_keys.insert(serde_json::to_string(e).unwrap()));
        let mut ref_keys=BTreeSet::new();
        expected.references.retain(|r|ref_keys.insert(serde_json::to_string(r).unwrap()));
        // Independently verify the production input after removing only the
        // deliberately new declaration rows and their exact containment.
        let mut canonical=cg_extract::extract(path,SOURCE,"typescript").unwrap();
        assert!(Declarations::detach(&mut canonical).unwrap().is_some());
        assert_eq!(canonical,expected);
        assert_eq!(expected.references.iter().filter(|r|r.from_node_id==owner.id
            && r.reference_name=="Payload" && r.reference_kind=="references" && r.line==2
            && r.column==expected_column).count(),1);
        // Feed the independent raw-derived canonical oracle to the actual overlay.
        expected.content_hash=crate::changes::digest(SOURCE);
        expected.source=Some(SOURCE.into());
        let docs=BTreeMap::from([(path.to_owned(),doc)]);
        let old=overlay::apply(std::slice::from_mut(&mut expected),&docs,None,0).unwrap();
        let opts=IndexOptions{scip:vec![artifact],..Default::default()};
        let report=index(&mut store,d.path(),"r",&opts).unwrap();
        let covered=store.snapshot("r").unwrap().unwrap();
        let actual=&covered.files[0];
        assert!(!present(actual));
        assert_eq!(actual.nodes,expected.nodes);
        assert_eq!(report.scip.definitions,old.definitions);
        assert_eq!(report.scip.references,old.references);
        assert_eq!(report.scip.unmatched,old.unmatched);
        let mut refs=actual.references.clone();
        let mut oracle=expected.references.clone();
        for r in refs.iter_mut().chain(oracle.iter_mut()) {r.candidates.clear();}
        assert_eq!(refs,oracle);
        assert!(refs.iter().any(|r| r.from_node_id==owner.id && r.scip_symbol.as_deref()==Some(alias_symbol)
            && r.reference_kind=="references"));
        assert!(!actual.nodes.iter().any(|n| n.scip_symbol.as_deref()==Some(method_symbol)));
        assert_eq!(actual.edges,expected.edges);
        assert_eq!(actual.nodes.iter().find(|n|n.id==alias.id).unwrap().scip_symbol.as_deref(),Some(alias_symbol));
        // Canonical source cache still contains declarations, but no covered
        // publication, pin, or reference owner may acquire their identities.
        assert!(store.raw_cache("r").unwrap().iter().any(|(_,f)|present(f)));
        assert!(!index(&mut store,d.path(),"r",&opts).unwrap().published);
        let mut fresh=Store::memory().unwrap();
        index(&mut fresh,d.path(),"r",&opts).unwrap();
        assert_eq!(fresh.snapshot("r").unwrap().unwrap().files,covered.files);
    }
}
