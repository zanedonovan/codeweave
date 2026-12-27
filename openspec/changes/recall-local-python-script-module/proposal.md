# Recall a local Python script dependency

A Python script can import a sibling module without a callable use, as the original extraction L8764 fixture demonstrates. Reuse normal module lookup first; otherwise admit only an unambiguous same-directory source candidate for navigation, never a speculative callable binding.
