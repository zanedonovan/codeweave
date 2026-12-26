"""Exact local-primary Context Builder declarations; archive CLI, default source retention off."""
NAME='context-navigation'
SOURCE='20f6cd8598df4c05db5a278f6f2e4d47d1aa77a6a56dab328e5a41bb444f08c0'
LINES=[168,182,189,205,214,224,238,251,264,278,290,303,318,329,348,354,365]
SCOPE='archive-cli; source-driven task context; default source retention off (not library probe)'
RETAINED_SCOPE='archive-cli; source-driven task context; explicit retained source diagnostic (no raw credit)'
COUNT_NAME='context-counts.jsonl'
def profiles():
    if LINES!=sorted(set(LINES)) or len(LINES)!=17:
        raise ValueError('changed context declaration census')
    return {NAME:dict(subject='archive-cli',family='context-navigation',
        runner='quality/context_archive_runner.py',selector='quality/phase16_sites.cjs',
        sources={'context':SOURCE},manifest='bc216e82ff89ed6ace6893a1d66c381a997f7e224e4b0b4229d20313916f24f7',
        count=17,declarations=17,sites={'context':LINES},aliases=('../src/index',),
        drivers=['quality/context_archive_profiles.py','quality/context_archive_lane.py',
            'quality/context_archive_audit.cjs','task_context/adapter.mjs','task_context/assertions.mjs'],
        copies={'adapter.mjs':'task_context/adapter.mjs'})}
