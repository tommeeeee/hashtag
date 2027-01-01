# Typed profile facts

The authenticated owner manages facts through:

- `GET /v1/profile/facts` — list non-purged facts owned by the caller.
- `POST /v1/profile/facts` — create a fact with a typed `key` and `value`.
- `DELETE /v1/profile/facts/{id}` — revoke the caller's fact; both matching and disclosure consent are immediately disabled.
- `POST /v1/profile/income-range-preview` — check the caller's own saved income band against a bounded range. It returns only `{ "matches": boolean }` and is limited to 10 requests per hour.

Supported fact keys include institution and aliases, course, education status, occupation, income, city, distance, relationship/marriage/children/relocation intent, values, finance, lifestyle, and dealbreakers. New facts default to private visibility and no matching or disclosure consent. Consent and visibility are independent; matching consent never implies permission to show a value.

Income is stored only as one of six fixed bands with a three-letter currency code and monthly, annual, or hourly period. Ranges use the same fixed-band boundaries; arbitrary salary amounts are rejected. The preview never returns an amount or band.

The public create request cannot set verification status or evidence. New facts are `self_declared`; evidence-reviewed and verified states require server-side evidence metadata and review timestamps. Expiry is limited to 1–365 days, after which the status is reported as `expired`. Revoked or expired fact data is retained only through its bounded retention deadline (30 days after expiry), then the hourly reaper deletes it.
