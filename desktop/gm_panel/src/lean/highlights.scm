; Colours before, or without, Lean's language server. Adapted from the queries of
; https://github.com/Julian/tree-sitter-lean (MIT, Julian Berman) to the names that Zed's
; themes use.

; ---------- comments ------------------------------------------------------

(line_comment)        @comment
(block_comment)       @comment
(doc_comment)         @comment.doc
(module_doc_comment)  @comment.doc

; ---------- literals ------------------------------------------------------

(num_lit)             @number
(scientific_lit)      @number
(char_lit)            @string
(str_lit)             @string
(raw_string)          @string
(interpolated_str)    @string
(escape_sequence)     @string.escape
(name_lit)            @string

(true_const)          @boolean
(false_const)         @boolean

((sorry) @keyword)    ; Lean tags `sorry`/`admit` as leanSorryLike

; ---------- type-level constants ------------------------------------------

(type_const)          @type
(sort_const)          @type
(prop_const)          @type

; ---------- identifiers ---------------------------------------------------

; Plain identifier — default to variable. More-specific queries below
; override for declaration names, types, etc.
(identifier)          @variable

; Holes & meta-variables.
(hole)                @variable.special
(synth_hole)          @variable.special
(named_hole (identifier) @variable.special)

; ---------- declaration names --------------------------------------------

(def       name: (identifier) @function)
(theorem   name: (identifier) @function)
(abbrev    name: (identifier) @function)
(opaque    name: (identifier) @function)
(constant  name: (identifier) @function)
(axiom     name: (identifier) @function)
(instance  name: (identifier) @function)

(structure name: (identifier) @type)
(inductive name: (identifier) @type)

(ctor       name: (identifier) @constructor)
(ctor_alt   name: (identifier) @constructor)

(field      name: (identifier) @property)

; Namespace / section names.
(namespace name: (identifier) @namespace)
(section   name: (identifier) @namespace)
(end       name: (identifier) @namespace)

; Universe names.
(universe  name: (identifier) @type)

; Import paths.
(import    name: (identifier) @namespace)
(open      namespace: (identifier) @namespace)
(open      only: (identifier)      @function)
(open      scoped: (identifier)    @namespace)
(export    namespace: (identifier) @namespace)
(export    only: (identifier)      @function)

; Attribute names.
(attributes name: (identifier) @attribute)

; Projection / field access.
(proj field: (identifier) @property)
(proj field: (num_lit)    @number)

; Named-argument labels.
(paren arg_name: (identifier) @variable)

; Function call: highlight the called name as @function when it's a
; bare identifier.
(app fn: (identifier) @function)

; ---------- keywords ------------------------------------------------------

; Module-system keywords. `module`/`prelude`/`public`/`meta`/`all` each
; have a same-named rule wrapping the literal, so we query the rules
; rather than the bare strings.
(moduleTk)  @keyword
(prelude)   @keyword
(public)    @keyword
(meta)      @keyword
(all)       @keyword
"import"    @keyword
(public_section) @keyword

[
  "namespace"
  "section"
  "end"
] @keyword

[
  "def"
  "theorem"
  "example"
  "abbrev"
  "instance"
  "axiom"
  "opaque"
  "constant"
  "structure"
  "inductive"
  "class"
] @keyword

[
  "variable"
  "universe"
  "universes"
  "open"
  "export"
  "extends"
  "deriving"
  "where"
] @keyword

[
  "noncomputable"
  "partial"
  "nonrec"
  "private"
  "protected"
  "unsafe"
  "mut"
  "scoped"
  "local"
] @keyword

[
  "#check"
  "#eval"
  "#print"
  "#reduce"
] @keyword

[
  "fun"
  "λ"
] @keyword

[
  "let"
  "have"
  "show"
  "from"
] @keyword

[
  "if"
  "then"
  "else"
] @keyword

[
  "match"
  "with"
] @keyword

[
  "by"
  "do"
] @keyword

[
  "forall"
  "∀"
  "exists"
  "∃"
] @keyword

; ---------- operators -----------------------------------------------------

[
  "→" "->" "↔" "<->" "↦" "=>"
  "∨" "||" "∧" "&&" "¬" "!"
  "=" "≠" "!=" "<" "≤" "<=" ">" "≥" ">="
  "∈" "∉" "⊆" "⊂" "⊇" "⊃"
  "≡" "≢" "~" "≃" "≅"
  "::" "++"
  "+" "-" "*" "/" "%"
  "∪" "∩" "\\"
  "^" "∘"
  "|>" "<|"
  ">>" "<<" ">>>" "<<<"
  ">>=" "=<<"
  "<$>" "<*>" "<|>" "<&>"
  "&&&" "|||" "^^^"
  "←" "<-"
] @operator

; ---------- punctuation ---------------------------------------------------

[":=" ":"] @operator
["," ";" "|"] @punctuation.delimiter
["(" ")" "{" "}" "[" "]" "⟨" "⟩" "⦃" "⦄" "{{" "}}"] @punctuation.bracket
["@[" "]"] @attribute

; ---------- raw atoms ----------------------------------------------------

["`" "'" "\"" "s!\"" "m!\""] @string
