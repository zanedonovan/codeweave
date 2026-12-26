"""Original literal import-catalog declarations; separate held indexer SDK."""
NAME='explicit-import-catalog'
SOURCE='ed1ba17aa8a0cf147176d820688ee300528272cd55a160c23a030c818884ec99'
LINES=[534,556,578,597,645,653,660,667,677,690,695,701,707,721]
SCOPE='candidate-import-catalog-probe explicit in-memory import catalog (not packaged CLI, route or compiler)'
ALIASES=('../src/types','../src/resolution/name-matcher','../src/resolution/import-resolver',
         '../src/resolution/frameworks','../src/resolution/types','../src/resolution',
         '../src/db/queries','../src/db','../src')
def profiles():
    if LINES!=sorted(set(LINES)) or len(LINES)!=14:raise ValueError('changed original import catalog census')
    return {NAME:dict(subject='import-catalog-probe',runner='quality/import_catalog_runner.py',
        selector='quality/phase16_sites.cjs',sources={'resolution':SOURCE},
        manifest='d8e191a9414f6e1d39334b706a729f2cde266fd46d31575854aee8cd3f9f4b63',
        count=14,declarations=14,sites={'resolution':LINES},aliases=ALIASES,
        drivers=['quality/import_catalog_profiles.py','quality/import_catalog_audit.cjs',
                 'quality/import_catalog_adapter.mjs','quality/import_catalog_probe.py','quality/library_probe.py'],
        copies={'adapter.mjs':'quality/import_catalog_adapter.mjs'})}
