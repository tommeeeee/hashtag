# Project: 200 Realistic Mock User Profiles, Cloudflare R2 Photos & Persona Generation

## Architecture
- **Data Scraping & Ingestion**:
  - `scripts/lib/scraper.mjs`: Scrapes 200 distinct individuals from RandomUser.me API partitioned deterministically into 100 male (`portraits/men/0..99.jpg`) and 100 female (`portraits/women/0..99.jpg`) profiles to mathematically guarantee 100% photo uniqueness.
  - `data/media/`: Local storage of scraped high-resolution human portrait photos organized by profile key `public/profiles/{user_id}/{asset_id}/card.jpeg`.
- **Cloudflare R2 Media Storage & CDN**:
  - `scripts/lib/r2-uploader.mjs`: S3-compatible Cloudflare R2 client (`@aws-sdk/client-s3` or SigV4 HTTP) uploading images to Cloudflare R2 bucket (`hastag-media`).
  - Attaches public Cloudflare R2 / Worker CDN URLs (`https://<MEDIA_CDN_BASE_URL>/public/profiles/{user_id}/{asset_id}/card.jpeg`) or local sandbox URLs to user records.
- **Persona & Prompt 1 Inference Engine**:
  - `scripts/lib/persona-generator.mjs`: Rich narrative synthesis engine generating 4–6 sentence authentic first-person Prompt 1 stories (500–800 chars) spanning 7 life dimensions (identity, career/education, lifestyle, hobbies, Schwartz values, MBTI personality, and domestic habits/pets).
  - Populates structured 6-layer persona inference: `discovered_attributes`, `traits`, `schwartz_values`, `lifestyle_aio`, `psychometrics`, `partner_preferences`, and 4 multi-aspect RAG chunks (`lifestyle_hobbies`, `personality_values`, `ideal_partner_criteria`, `synthesized_persona_tags`).
- **Complete Application Schema & Auth Linkage**:
  - Ensures every record contains complete non-null fields across:
    - Auth & Login: `user_id`, `phone`, `email`, `password_hash`, `password` (ready for immediate login swap).
    - Profile: `display_name`, `status`, `education`, `birth_date`, `gender`, `occupation`, `hobbies`, `preferences`, `country`, `photos`.
    - Notifications: `notification_settings`, `push_token`.
    - WebSocket Chat: `chat_profile`, ready for instant chat / messaging.
- **Dataset Export**:
  - `data/mock_users_200.json`: Canonical structured export containing all 200 fully populated profiles.
- **Automated Verification**:
  - `scripts/verify-mock-users.mjs`: Standalone verification runner testing cardinality (200), uniqueness, schema completeness, Prompt 1 narrative quality, and asynchronous HTTP status 200 reachability of all R2 photo URLs, exiting with code 0.

## Feature Inventory
| # | Feature | Description | Milestone | Source |
|---|---------|-------------|-----------|--------|
| 1 | Public Demographic & Portrait Scraping | Scrape 200 distinct profiles from RandomUser.me with 100% photo uniqueness (100 men `men/0..99.jpg`, 100 women `women/0..99.jpg`) | M1 | ORIGINAL_REQUEST §R1 |
| 2 | Cloudflare R2 Photo Storage & Upload | Upload photos to Cloudflare R2 (`public/profiles/{user_id}/{asset_id}/card.jpeg`) and attach publicly accessible R2 image URLs returning HTTP 200 | M1 | ORIGINAL_REQUEST §R1 |
| 3 | Rich Prompt 1 Inference Narratives | Multi-sentence (4–6 sentences, 500–800 chars) authentic first-person Prompt 1 narratives spanning 7 life dimensions without generic mock templates | M2 | ORIGINAL_REQUEST §R2 |
| 4 | 6-Layer Persona Inference Fields | Full population of `discovered_attributes`, `traits`, `schwartz_values`, `lifestyle_aio`, `psychometrics`, and 4-aspect `rag_chunks` | M2 | ORIGINAL_REQUEST §R2 |
| 5 | Complete User Schema Population | Complete non-null population of auth/login swap credentials, profile fields, notifications, and WebSocket chat profiles | M2 | ORIGINAL_REQUEST §R2 |
| 6 | Structured JSON Dataset Export | Export exactly 200 fully populated user profiles to `data/mock_users_200.json` ready for database seeding and match testing | M3 | ORIGINAL_REQUEST §R3 |
| 7 | Standalone Automated Verification Script | Executable verification script (`scripts/verify-mock-users.mjs`) asserting 200 count, zero nulls, narrative depth, and HTTP 200 R2 photo status, exiting 0 | M3, M4 | ORIGINAL_REQUEST §R4 |

## Milestones & Workstreams
| # | Milestone Name | Scope & Exclusive File Boundaries | Dependencies | Status |
|---|----------------|------------------------------------|--------------|--------|
| M1 | Public Scraping & Cloudflare R2 Photo Pipeline | `scripts/lib/scraper.mjs`, `scripts/lib/r2-uploader.mjs`, `data/media/` | none | DONE |
| M2 | Rich Persona & Multi-Aspect Prompt 1 Inference Engine | `scripts/lib/persona-generator.mjs`, `scripts/lib/schema-builder.mjs` | M1 | PLANNED |
| M3 | Dataset Export & Automated Verification Script | `scripts/generate-mock-users.mjs`, `scripts/verify-mock-users.mjs`, `data/mock_users_200.json` | M1, M2 | PLANNED |
| M4 | Final Milestone: Full Verification & Adversarial Hardening | Phase 1: 100% verification script execution & schema validation. Phase 2: Adversarial coverage hardening & forensic integrity audit. | M1, M2, M3 | PLANNED |
| E2E | Dual-Track Test Suite | `scripts/tests/test_mock_dataset.mjs`, `scripts/verify-mock-users.mjs` | none | PLANNED |

## Interface Contracts

### 1. Mock User Profile JSON Schema (`data/mock_users_200.json`)
```json
[
  {
    "user_id": "UUID-v4 string",
    "phone": "+66812345678 (E.164 unique)",
    "email": "firstname.lastname@example.com (unique)",
    "password": "SecurePassword123! (plain for login swap testing)",
    "password_hash": "$argon2id$... (Argon2id hash for direct db seed)",
    "display_name": "Firstname L.",
    "status": "Available / Looking for relationship",
    "gender": "male | female",
    "birth_date": "YYYY-MM-DD (age 18-120)",
    "age": 28,
    "country": "Thailand",
    "education": "Chulalongkorn University / Bachelor of Science",
    "occupation": "Software Engineer / Architect",
    "hobbies": ["coffee brewing", "trail running", "analog photography"],
    "preferences": "Looking for curious, empathetic partner who loves outdoor trips",
    "photos": [
      {
        "id": "asset-uuid",
        "url": "https://<MEDIA_CDN_BASE_URL>/public/profiles/<user_id>/<asset_id>/card.jpeg",
        "position": 0,
        "is_primary": true
      }
    ],
    "avatar_url": "https://<MEDIA_CDN_BASE_URL>/public/profiles/<user_id>/<asset_id>/card.jpeg",
    "self_prompt": "First-person authentic multi-sentence narrative spanning 500-800 characters...",
    "partner_prompt": "First-person partner criteria narrative...",
    "persona": {
      "schema_version": 3,
      "self_profile": {
        "display_name": "Firstname L.",
        "age": 28,
        "gender": "male",
        "country": "Thailand",
        "education": "...",
        "occupation": "...",
        "mbti": "INTJ",
        "discovered_attributes": [
          {
            "dimension": "lifestyle",
            "label": "Coffee Culture",
            "value": "Specialty pour-over enthusiast",
            "evidence": "...",
            "confidence": 0.95,
            "filter_type": "DEALMAKER",
            "ontology_path": "lifestyle/culinary/coffee"
          }
        ],
        "traits": [...],
        "schwartz_values": [...],
        "lifestyle_aio": {...}
      },
      "partner_preferences": {
        "discovered_attributes": [...],
        "dealbreakers": [...],
        "dealmakers": [...]
      }
    },
    "rag_chunks": {
      "lifestyle_hobbies": "Contextualized text for aspect 1...",
      "personality_values": "Contextualized text for aspect 2...",
      "ideal_partner_criteria": "Contextualized text for aspect 3...",
      "synthesized_persona_tags": "Contextualized text for aspect 4..."
    },
    "notifications": {
      "push_token": "ExponentPushToken[...]",
      "email_notifications": true,
      "chat_notifications": true,
      "match_notifications": true
    },
    "chat_profile": {
      "is_online": false,
      "last_seen_at": "ISO-8601 timestamp",
      "conversation_enabled": true
    }
  }
]
```

### 2. Standalone Verification Contract (`scripts/verify-mock-users.mjs`)
- **Invocation**: `node scripts/verify-mock-users.mjs [path_to_json]` (default `data/mock_users_200.json`)
- **Assertions**:
  1. Record count === 200.
  2. Distinctness: 200 unique `user_id`, `phone`, `email`, and `avatar_url`.
  3. Schema Completeness: zero `null` or `undefined` values across all required fields.
  4. Prompt 1 Quality: `self_prompt` sentence count >= 3, length >= 200 chars, no banned template phrases.
  5. Photo Accessibility: Asynchronous HTTP HEAD/GET against all 200 `avatar_url` endpoints returning HTTP 200 OK with `image/jpeg` content type.
- **Exit Code**: `0` on 100% pass, non-zero on any failure.

## Code Layout
- `scripts/`: Executable generation and verification scripts (`generate-mock-users.mjs`, `verify-mock-users.mjs`).
- `scripts/lib/`: Modular scrapers, R2 uploaders, persona generators, and schema validators.
- `data/`: Generated dataset output (`data/mock_users_200.json`).
- `data/media/`: Local storage of scraped high-res human photos.
