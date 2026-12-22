#!/usr/bin/env python3
"""Exercise five source identity/lifecycle faults against the actual SQLite pipeline."""
import importlib.util
from pathlib import Path
f=Path(__file__).resolve().parents[1]/'sidekiq_nix/mutate.py';s=importlib.util.spec_from_file_location('controls',f);m=importlib.util.module_from_spec(s);s.loader.exec_module(m)
FAULTS=[('django-any-path-import','django_urls','(Some("django.urls"), "path" | "re_path")','(Some(_), "path" | "re_path")'),('django-use-wrong-kind','django_urls','(k == kind).then','(!k.is_empty()).then'),('django-stale-urlconf','django_urls','if supported && !routes.is_empty()', 'if !routes.is_empty()'),('flask-only-first-http-method','web_routes','if !values.contains(&v) {','if values.is_empty() {'),('flask-lose-imported-blueprint','web_routes','matches!(origin, "Blueprint" | "Flask")','matches!(origin, "Flask")')]
if __name__=='__main__':m.main(FAULTS,'python_frameworks','cg-indexer-python-routes-mutation','Five hand-selected Django/Flask scope, role and declaration mutations; not exhaustive.')
