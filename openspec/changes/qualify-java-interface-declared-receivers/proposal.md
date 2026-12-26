## Why

Java public interfaces frequently define the static receiver contract for services. The existing typed-parameter and constructor-assigned-field bridge resolves ordinary classes, but withholds otherwise identical calls when the declared type is an interface.

## What Changes

- Admit a bounded, explicitly imported public interface's own bodyless instance method declarations through the same provider/member authority used for classes.
- Preserve natural raw call sites and bind to the declaration, never an implementation selected at runtime.
- Mark interface-declaration navigation explicitly while retaining possible-virtual dispatch and existing strict source, compiler and ambiguity boundaries.

## Impact

Java local source navigation, derivation revision and focused controls. No dependency injection, runtime dispatch, Java classpath resolver, or compiler-exact generalization.
