## Why
A source class implementing Spring's ApplicationListener<E> cannot use an arbitrary POJO as E. On the existing Spring fixture the graph links a legacy listener despite its event type not satisfying the published Java interface. Conversely, an @EventListener method can receive a plain object. Treating both forms alike misleads callers.

## What Changes
Require a source-proved subclass of Spring ApplicationEvent for legacy interface navigation; retain independent annotation-based payload handling. Record the dispatch as a possible source relationship, not evidence that a container registered the bean. Exercise the independently selected 23 existing framework bodies (80 static assertions); preserve any invalid original expectation and keep compiler-backed counterexamples separately.

## Impact
Local Java indexing; reference replay and graph/cache lifecycle checks. No cloud dependencies, running Spring or Kotlin build targets.
