# mica

a markuplang taking inspiration from [kami](https://github.com/Lilith-In-Starlight/kami-parser), my friend's "machine-first human-also-first" markup language. the etymology of mica is probably obvious from that. it doesn't stand for anything.

very much a work in progress

the renderer is not a sanitizer, i.e. it won't stop you from writing Bad Evil html

## implemented syntax

### parsing

adjacent nonblank lines are joined into a single paragraph. newlines are preserved, but unless you're doing some css trickery this shouldn't affect how the html appears when rendered.

**ascii whitespace** is a space u+0020 or a tab u+0009. block markers can have any amount of ascii whitespace before them and must have at least one ascii whitespace between itself and its content

### attributes

`{#id .class key=value flag}` in any order. attributes are often called **attrs** for short. `#` introduces an id, `.` introduces a class, and other entries are ordinary html attributes.

values can be un- or single- or double-quoted. quoted values can contain spaces

when attrs are attached directly to a marker or inline element, no whitespace may intervene between them and the thing they attach to. where each kind of attr can go is described alongside the relevant syntax below.

### verbatim and comments

verbatim regions are created with backticks and win over everything wrt precedence, except possibly comments

**inline verbatim regions** look like `` `this` ``, with at least 1 backtick and the same number of backticks on either side. they can span multiple lines, causing the newlines to become spaces. one leading and trailing space is stripped if both are present and the content isn't entirely whitespace. attributes may follow the *closing* run of backticks directly

**fenced verbatim regions** are similar except that the backticks are on their own lines, there are at least 3 backticks, and the *opening* fence can have an optional language and attributes, e.g.
````mic 
```rust{.example}
fn main() {}
```
````
this becomes `<pre class="example"><code class="language-rust">fn main() {}</code></pre>`

**inline comments** start with `%%` and consume the rest of the line, unless the comment marker is inside a matched code span

**block comments** are surrounded by lines containing the same number of `%`s, so long as that number is at least 3 and the `%`s are the only thing on their respective lines.
```mic
%% inline comment 

%%%
block comment
%%%
```

### inline

| write   | get        |
|---------|------------|
| `*a*`   | `<b>`      |
| `**a**` | `<strong>` |
| `_a_`   | `<i>`      |
| `__a__` | `<em>`     |
| `^a^`   | `<sup>`    |
| `^^a^^` | `<ins>`    |
| `~a~`   | `<sub>`    |
| `~~a~~` | `<del>`    |
| `+a+`   | `<u>`      |
| `;;a;;` | `<dfn>`    |

`* ^ ~` are **permissive** and can work mid-word. `_ + ;` are **strict** and only work at word boundaries

a backslash before punctuation or a symbol escapes it
```
\*not bold*
```
verbatim wins, though, so to prevent a verbatim region from forming you may only escape the *first opening* backtick

a backslash immediately before a newline produces a hard break `<br />`

brackets do a few different things:
* **links:** `[a](href)`, `[a](<href with spaces>)`. destinations can contain balanced parentheses
* **images**: `![alt](src)`. the alt can contain mica, but the formatting will be discarded, e.g. `![*b*](src)` will just result in `<img src="src" alt="b" />`
* **spans:** `[span]{attrs}`

attrs can follow an entire inline element directly, including styled text, code, links, images, and spans:
```mic
**strong**{.red}
[a](https://example.com){.external}
```

without a destination or attrs, brackets are literal

### blocks

**paragraphs** are the default block. certain block markers have both a **line form** (the usual) and a **container form** which allow it to contain other blocks. the container form for a given line form, say `@{attrs} content` (hypothetical), is always `@:{attrs}\ncontent\n:@`

`<> ` at the start of a paragraph suppresses the `<p>` tag; this is called a **bare paragraph** 

**headings** start with `# ` through `###### `. attributes can go directly after the hashes
```mic
# h1
## h2
###{#myh3} my h3
```

**horizontal rules** are lines containing at least 3 hyphens, optionally followed by attributes and whitespace

**blockquotes** can use line form or container form. in the line form, continuations are automatic for 1 paragraph; if you need to quote multiple paragraphs or anything else, use the block form:
```mic
> quoted p
the same quoted p

>:{.pullquote}
# quoted h1
<> quoted bare p
:>
```

**attr lines** contain only attrs and attach to the next block. multiple consecutive attr lines merge together, and attrs disappear if there is no following block:
```mic
{#intro}
{.important}
# Introduction
```

**block attrs** go directly after an opening block marker, as with the heading and blockquote examples above

### lists

`* ` makes an unordered list item and `#. ` makes an ordered one. adjacent items of the same kind form one list
```mic
* apples
* pears
more pears

#. first
#. second
```

nesting goes by the number of `*`s or `#`s rather than by indentation. nesting different list types works by repeating the marker of the *child* list type. skipping a level only nests one level deeper
```mic
* fruit
##. apples
##. pears
* vegetables
```

a list ends at a blank line or any other kind of block. switching between `*` and `#.` at the same depth starts a new list

**container items** hold other blocks. they open with `*:` or `#.:` and close with `:*` or `:#.`, matching the depth (`**:` closes with `:**`). `* a` means the same as
```mic
*:
<> a
:*
```
so a line item's text isn't wrapped in `<p>`, but paragraphs in a container item are

attrs after the marker go on the item (`*{.done} a`, `*:{.done}`). an attr line before a list goes on the whole list, so one in the middle of a list starts a new list
```mic
{.shopping}
* milk
*{.urgent} eggs
```

### definition lists

`; ` makes a term and `= ` makes a definition. adjacent terms and definitions form one list, in any number and order
```mic
; mica
= a markup language
= a shiny mineral
```

lazy continuation, attributes, and blank lines work like they do for other lists. the container forms are `;:` to `:;` and `=:` to `:=`
```mic
; term
=:
first paragraph
 
second paragraph
:=
```

`;` and `=` don't nest by repeating them: `;; ` and `== ` are literal. to put a definition list inside a definition, use a container. `*` and `#.` lists can nest under a term or definition as usual
```mic
; fruit
= things like
** apples
** pears
```

### tables

adjacent table rows form a table. most cells start with `| ` and end with ` |`. add `*` after the opening pipe to make it a header cell. the leading rows made up of header cells form the table's `<thead>`, with the remaining rows in `<tbody>`. to put a literal pipe inside a cell, use `\|`
```mic
|* name |* age |
| Alice | 21   |
```

**cell attrs** go directly after the cell opener (and after `*`, if present). **row attrs** go directly after the final closing pipe. an attr line before the table attaches to the entire table
```mic
{.striped}
|*{.key} name |* age |{.green}
| Alice | 21 |
```

put `+ ` and a caption immediately before the first row to add a `<caption>`
```mic
+ *People*
|* name |* age |
| Alice | 21 |
```

for a cell that needs block content, end the row line with `|:` and close the cell with `:|`. the contents are parsed as ordinary blocks, so paragraphs keep their `<p>` tags. the row can continue after the closing marker; write `:|:` to close one block cell and open another in the same row.
```mic
|:
# notes
* one
* two
:| ordinary cell |
```

for rowspans and colspans, `|<` extends the cell immediately to the left, and `|^` extends the cell immediately above. use these in place of a cell's content. the resulting span must be rectangular
```mic
| a |< |
|^ |< |
```
