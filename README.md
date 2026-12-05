# mica

a markuplang taking inspiration from
[kami](https://github.com/Lilith-In-Starlight/kami-parser), my
friend's "machine-first human-also-first" markup language. the
etymology of mica is probably obvious from that. it doesn't stand for
anything.

very much a work in progress

the renderer is not a sanitizer

## implemented syntax

```
%% comment (doesn't do anything yet)

\ to escape any mica syntax

%% taken from kami
*b* _i_ **strong** __em__

+u+

%% taken from pymdownx
^sup^ ~sub~
^^ins^^ ~~del~~

%% invented for mica afaict
;;dfn;;

`code` %% not really

[a](href)
![img](src)
[span]{.class #id data-key=value}
[nothing] %% these brackets stay literal
```
