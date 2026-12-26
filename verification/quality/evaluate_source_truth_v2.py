"""Versioned supplementary source qualification; raw/v1 remain unchanged.

This evaluator only accepts the reviewed receipt schema. A separate custody
entrypoint binds actual terminal hashes, outputs and tool/build identities.
"""
from collections import Counter

from check_reference import PIN, SETS, measure
from source_truth import SYNTHESIS, TESTS, canonical, evaluate as legacy_evaluate, reviewed_controls, require
from semantic_policy import assess, policy, key
from semantic_navigation import evaluate as navigation_evaluate
from source_truth_v2 import EVENT_ID, interface_plan
from interface_truth_v2 import qualify_interface
from event_truth_v2 import qualify_event


def locate(rows, suite, test):
    found = [row for row in rows if (row.get('suite') or 'frameworks-integration.test.ts', row['test']) == (suite,test)]
    require(len(found)==1, 'unexpected exact raw fixture multiplicity')
    return found[0]


def evaluate_v2(inputs, historical, static, cli, digest, semantic, navigation, legacy, interface, event,
                compiler_body, compiler_terminal, graph_sha, reference_cli_sha):
    """Independent typed re-adjudication of two named contradictions.

    No mutation, filtering or replacement of v1 failure strings: the public
    v1 evaluator is rerun on its original inputs and its full decision compared
    unchanged. V2 traverses all raw fixture/domain identities independently.
    """
    old = legacy_evaluate(inputs,historical,static,cli,digest,semantic,navigation)
    require(canonical(old)==canonical(legacy), 'actual legacy decision changed')
    require(old['source_truth_pass'] is False and old['raw_inclusion_pass'] is False,
            'different v1/raw disposition requires separate review')
    # Full legacy evaluation above already verifies fixed policy provenance and
    # all six static controls. Preserve original ordered policy receipt; create
    # a distinct in-memory subview for the unchanged v1 rules only. This is not
    # a rewritten raw/legacy measurement or a reassigned failure string.
    plans=policy();target=interface_plan();label=target['id']
    require([r['id'] for r in semantic['cases']]==[p['id'] for p in plans], 'semantic project inventory changed')
    [interface_row]=[r for r in semantic['cases'] if r['id']==label]
    unchanged_plans=[p for p in plans if p['id']!=label]
    unchanged={**semantic,'cases':[r for r in semantic['cases'] if r['id']!=label]}
    domains,additional,issues=assess(unchanged,digest,plan_loader=lambda:unchanged_plans)
    newest,corrections,navigation_issues=navigation_evaluate(navigation,digest)
    require(not(domains.keys() & newest.keys()), 'overlapping semantic/navigation domains')
    domains.update(newest);additional.extend(corrections);issues.extend(navigation_issues)

    raw_interface=locate(inputs[target['bundle']]['cases'],target['suite'],target['test'])
    require(canonical(raw_interface['files'])==canonical(target['inputs']), 'raw interface fixture changed')
    require(raw_interface['port']=='indexed' and raw_interface['reference']=='indexed', 'interface raw publication failed')
    interface_disposition=qualify_interface({name:raw_interface[name] for name in target['reference_domains']},
        interface_row,interface,digest,graph_sha)
    for name in target['reference_domains']:
        ident=(target['bundle'],target['suite'],target['test'],name)
        require(ident not in domains, 'overlapping typed interface domain')
        domains[ident]=(interface_row['domains'][name]['raw_facts'],set(),set())
    raw_event=locate(inputs[EVENT_ID[0]]['cases'],EVENT_ID[1],EVENT_ID[2])
    event_disposition=qualify_event(raw_event,event,compiler_body,compiler_terminal,digest,graph_sha,reference_cli_sha)
    require(EVENT_ID not in domains, 'overlapping typed event domain')

    consumed=set();event_consumed=False;explained=[];metrics={};raw_pass=True
    controls=reviewed_controls();indexed={r['case']:r for r in controls}
    require(len(controls)==len(indexed)==6 and set(indexed)==set(TESTS)|{k+'/repaired' for k in TESTS},'historical control inventory changed')
    require(set(inputs)==set(historical)==set(SETS),'missing or unexpected raw fixture bundle')
    for bundle,(count,groups) in SETS.items():
        report=inputs[bundle];gaps,totals=measure(report,historical[bundle],count,groups,digest)
        metrics[bundle]=totals
        raw_pass &= not gaps and bool(totals) and all(found==n for found,n in totals.values()) and any(n>0 for _,n in totals.values())
        if gaps:issues.append({'rule':'raw-publication','bundle':bundle,'incomplete':gaps})
        if not any(n>0 for _,n in totals.values()):issues.append({'rule':'raw-empty','bundle':bundle})
        for row in report['cases']:
            if (row.get('rust') if bundle==SYNTHESIS else row.get('port'))!='indexed':continue
            facts=row['observed'] if bundle==SYNTHESIS else {k:row[k] for k in groups}
            for category,obs in facts.items():
                identity=(bundle,row.get('suite') or 'frameworks-integration.test.ts',row['test'],category)
                missing=obs['reference']-obs['found_in_rust' if bundle==SYNTHESIS else 'exact']
                if identity in domains:
                    fresh,missing_pairs,admitted=domains[identity];consumed.add(identity)
                    require(canonical(fresh)==canonical(obs) and len(missing_pairs)==missing,'fresh natural-pair measurements contradict raw counts')
                    for unknown in sorted(missing_pairs-admitted):
                        issues.append({'rule':'unadmitted-pair','identity':identity,'pair':unknown})
                    continue
                if identity==EVENT_ID:
                    # The verified typed event function already binds exact
                    # raw counts + one_missing + full independent raw pair census.
                    require(not event_consumed and missing==1,'wrong typed event omission count')
                    event_consumed=True;continue
                if not missing:continue
                # The existing three independently reviewed source omissions
                # retain the same exact fixture and single-missing requirements.
                if (bundle!=SYNTHESIS or category not in TESTS or row['suite']!=category+'-synthesizer.test.ts'
                        or row['test']!=TESTS[category] or row['files']!=indexed[category]['input_sha256']):
                    issues.append({'rule':'unmatched','identity':identity,'missing':missing});continue
                fixture=indexed[category]
                forbidden=[c['pair'] for c in fixture['controls'] if c['truth']!='supported']
                require(len(forbidden)==1,'historical omission scope changed')
                if missing!=1 or canonical(obs.get('one_missing'))!=canonical(forbidden[0]):
                    issues.append({'rule':'historical-omission-mismatch','identity':identity,'missing':missing});continue
                explained.append({'case':category,'pair':forbidden[0],'reason':fixture['reason']})
    if consumed!=set(domains):issues.append({'rule':'incomplete-semantic-domain-inventory'})
    if not event_consumed:issues.append({'rule':'missing-typed-event-domain'})
    if Counter(r['case'] for r in explained)!=Counter(TESTS.keys()):issues.append({'rule':'historical-omission-inventory'})
    require(canonical(metrics)==canonical(old['raw_reference_metrics']), 'v2 raw denominator/count drift')
    require(raw_pass is old['raw_inclusion_pass'], 'v2 raw disposition drift')
    require(canonical(explained)==canonical(old['reviewed_source_omissions']), 'v2 changed prior exact source omission inventory')
    # Interface policy's old rejection reason is not an allowed omission in V2;
    # no other reviewed source relationship should be changed or lost.
    require(canonical(additional)==canonical(old['additional_verified_source_relationships']), 'v2 changed unaffected source relationship inventory')
    return {'schema':'source-qualified-v2','reference':PIN,'binary_sha256':digest,'graph_sha256':graph_sha,
            'fixture_count':sum(n for n,_ in SETS.values()),'legacy_source_truth_pass':old['source_truth_pass'],
            'raw_inclusion_pass':raw_pass,'legacy_decision':old,'raw_reference_metrics':metrics,
            'reviewed_source_omissions':explained,'additional_verified_source_relationships':additional,
            'typed_dispositions':[interface_disposition,event_disposition],'source_qualified_v2_pass':not issues,
            'other_failures':issues,'new_raw_credit':0,'release_qualified':False,
            'scope':'Supplementary source qualification on 81 exact local fixtures, not raw inclusion, whole-system parity, coverage, runtime or release.'}
