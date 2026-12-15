# Translating

Myne has its own small translation table in `src/i18n.rs`: English and Spanish.
Every text of the interface is a `Key`, and `text(lang, key)` has one line per
key and language, so a text missing in a language does not compile.

## Adding a language

1. Add the language to `Lang` and to `Lang::ALL`, with its `name` (written in
   itself) and its `code`.
2. The compiler then points at every `(Key, Lang)` pair that has no text. Write
   them.
3. `cargo test` checks that every language uses the same `{placeholders}` as
   English.

## Adding a text

Add a variant to `Key` and its lines to `text`. Show it with `i18n::t(Key::X)`,
or `i18n::fill(Key::X, &[("name", value)])` when it has `{name}` placeholders;
keep the placeholders as they are in every language. Never write a
user-visible string anywhere else.

Messages that groff itself writes are not translated.

## Which language is used

The `language` setting (`en`, `es`, or empty to follow the system) decides. The
system's language comes from `LC_ALL`, `LC_MESSAGES` or `LANG`, so on Windows
and macOS it is English until the preference is set.
