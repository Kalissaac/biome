---
"@biomejs/biome": minor
---

Added support for formatting HTML embedded in JavaScript `html` tagged template literals (as used by `lit`). When `javascript.experimentalEmbeddedSnippetsEnabled` is on, Biome now formats the HTML inside `` html`...` `` templates that have no interpolations.

```diff
- const tpl = html`<div    class="x"   >hello</div>`;
+ const tpl = html`
+ 	<div class="x">hello</div>
+ `;
```
