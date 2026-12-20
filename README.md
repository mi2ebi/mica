# mica

a markuplang taking inspiration from
[kami](https://github.com/Lilith-In-Starlight/kami-parser), my
friend's "machine-first human-also-first" markup language. the
etymology of mica is probably obvious from that. it doesn't stand for
anything.

very much a work in progress

the renderer is not a sanitizer, i.e. it won't stop you from writing
Bad Evil html

## implemented syntax

`%%` starts a line comment

### blocks

````mic
a paragraph. lines are joined %% soft break
into one paragraph,

and a blank line starts the next one.

<> creates a bare paragraph (no \<p>)

# h1
through
###### h6

--- %% hr

```rust
fenced code. the closing fence must be exactly as long
as the opening one
```
````

spaces and tabs before block markers are ignored. a fence's info
string is a language, attrs, or both (`` ```rust{#x} ``), and can't
contain backticks

### attributes

```mic
{#id .class key=value flag} %% on its own line, applies to the next block
# heading

#{.x} heading %% or right after the marker

*bold*{.x} `code`{#y}
[link](href){.z}
```

attributes can include `#id` and `.class` as shorthand, and otherwise
`key`, `key=value`, `key='quoted'` or `key="quoted"`.

inline attrs must directly follow the thing they attach to. after
whitespace, or with nothing to attach to, `{...}` is literal text. a
group containing `%%` is never attrs

### inline

| write   | get        | write   | get     |
|---------|------------|---------|---------|
| `*a*`   | `<b>`      | `^a^`   | `<sup>` |
| `**a**` | `<strong>` | `~a~`   | `<sub>` |
| `_a_`   | `<i>`      | `^^a^^` | `<ins>` |
| `__a__` | `<em>`     | `~~a~~` | `<del>` |
| `+a+`   | `<u>`      | `;;a;;` | `<dfn>` |

`*`, `^` and `~` work mid-word (`H~2~O`). `_`, `+` and `;;` only work at
word boundaries

```mic
`code` ``a ` b`` %% longer fences hold backticks

[a](href) [a](<href with spaces>)
![alt](src) %% image

[span]{.class #id data-key=value}
[nothing] %% brackets without attrs/url after them stay literal

line ending in a backslash\
is a hard break (\<br />)
```

no special syntax for titles besides `{title='...'}`

### comments and escapes

```
%% a comment, to the end of the line, anywhere outside code

text %% so this is trimmed too

%%%
a block comment: the opener and closer are on their own lines
and must be the same length
%%%

\* a backslash before punctuation makes it literal
\%% even a comment starter
```

verbatim wins, meaning `%%` inside a code span or fence is literal,
and otherwise comments hide any backticks after them.

