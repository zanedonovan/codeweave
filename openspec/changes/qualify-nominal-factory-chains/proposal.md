## Why

The unchanged Swift and Dart resolution bodies miss source-backed constructor/factory result navigation. Conversely two upstream C# fixtures expect inaccessible private methods called outside their class. Returning similarly named members would manufacture calls.

## What changes

Add narrow same-file nominal call resolution with language-specific accessibility, argument and uniqueness guards. Record negative/corrected C# examples separately from literal outcomes. Ordinary Dart construction must remain class instantiation, not a fictional constructor method.
