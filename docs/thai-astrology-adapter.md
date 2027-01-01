# Thai astrology adapter boundary

The Thai adapter currently accepts attributed facts as import-only records. It
does not calculate lagnā, houses, planets, house lords, interpret folk
compatibility rules, or produce pair findings or a score. Chart categories and
folk-method claims use separate fact keys so they cannot be silently treated as
the same method.

Each import carries a positive chart revision, which is propagated unchanged to
the platform revision; revision zero is rejected.
Imported JSON strings become unquoted platform text, while arrays/objects and
other non-string JSON values use their JSON serialization as platform text. The
original typed JSON value remains in the fact extension in either case.

The project specification points to the Ubon Ratchathani University Esanpedia
entry for “สมพงศ์สายแนน”:

- https://esanpedia.ubu.ac.th/esaninfo/?p=5997

The page could not be retrieved on 2027-01-01 (hostname lookup failed). The
entry title and URL above are carried forward from the project specification;
its school, calendar, rules, examples, and counterexamples have not been
independently verified. Accordingly, no method-specific rules or compatibility
score are implemented. An import must retain source references for facts and
for any supplied school/calendar label; an unverified reference is explicitly
represented as such.

Tests use synthetic values only to demonstrate conversion, attribution, unknown
facts, and separation of folk-method records from chart facts. They are not
examples of Thai astrological rules or outcomes.
