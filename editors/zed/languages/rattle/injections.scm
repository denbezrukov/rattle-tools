((macro_invocation
  (token_tree) @injection.content)
 (#set! injection.language "rattle")
 (#set! injection.include-children))

((macro_rule
  (token_tree) @injection.content)
 (#set! injection.language "rattle")
 (#set! injection.include-children))

; AnTT proof text inside contract braces (trim the outer braces).
((antt_block (antt_content) @injection.content)
 (#set! injection.language "antt"))
