# Handoff Report: Milestone 1 Scraper & Image Downloader Architecture

**Agent Role**: Milestone 1 Scraper Implementation Explorer (`teamwork_explorer_m1_1`)  
**Working Directory**: `/Users/nammon/Documents/ChatGPT/New project/hastag/.agents/teamwork/teamwork_explorer_m1_1`  
**Target Milestone**: Milestone 1 (Public Scraping & Cloudflare R2 Photo Pipeline)  
**Target File**: `scripts/lib/scraper.mjs`  
**Date**: 2026-11-07  

---

## 1. Observation

### 1.1 Project Specification & Requirements
1. **Global Project Scope (`PROJECT.md`)**:
   - Lines 4–6:
     > "`scripts/lib/scraper.mjs`: Scrapes 200 distinct individuals from RandomUser.me API partitioned deterministically into 100 male (`portraits/men/0..99.jpg`) and 100 female (`portraits/women/0..99.jpg`) profiles to mathematically guarantee 100% photo uniqueness."
     > "`data/media/`: Local storage of scraped high-resolution human portrait photos organized by profile key `public/profiles/{user_id}/{asset_id}/card.jpeg`."
   - Line 27:
     > "Feature 1: Public Demographic & Portrait Scraping | Scrape 200 distinct profiles from RandomUser.me with 100% photo uniqueness (100 men `men/0..99.jpg`, 100 women `women/0..99.jpg`) | M1 | ORIGINAL_REQUEST §R1"
   - Line 38:
     > "Milestone M1: Public Scraping & Cloudflare R2 Photo Pipeline | `scripts/lib/scraper.mjs`, `scripts/lib/r2-uploader.mjs`, `data/media/` | Dependencies: none | Status: PLANNED"

2. **Dispatch Directive (`DISPATCH.md`)**:
   - Lines 4–12:
     > "Investigate and design `scripts/lib/scraper.mjs`:
     > 1. Implement scraping from RandomUser.me API:
     >    - Deterministic partition: 100 men (`men/0..99.jpg`) and 100 women (`women/0..99.jpg`) to guarantee 100% photo uniqueness across all 200 users without collisions.
     >    - Extract raw demographic fields from RandomUser.me (name, gender, age, birth date, email, phone, location/coordinates, nat).
     > 2. Image download and local persistence:
     >    - Download the 200 distinct JPEG portraits concurrently with error handling and retry.
     >    - Save local files under `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg`.
     >    - Validate image headers (JFIF / JPEG magic bytes).
     > 3. Provide concrete code structure, function signatures, dependencies, and test commands."

### 1.2 Existing Codebase Infrastructure & Path Constraints
1. **Cloudflare CDN Worker Routing (`infra/media-cdn/worker.mjs`)**:
   - Line 7:
     > `if (!/^public\/profiles\/[a-f0-9-]{36}\/[a-f0-9-]{36}\/(thumb|card|hero)\.jpeg$/.test(key)) {`
   - Line 19:
     > `headers.set('Content-Type', 'image/jpeg');`
   - *Observation*: The storage path must match `public/profiles/{uuid_v4}/{uuid_v4}/(thumb|card|hero).jpeg`. Any deviation from 36-character lowercase UUIDs or variant names causes an immediate HTTP 404 from the edge CDN.

2. **Backend Media Domain Magic Bytes (`backend/src/domain/media.rs`)**:
   - Lines 117–120:
     > ```rust
     > pub fn sniff_format(bytes: &[u8]) -> Option<InputFormat> {
     >     if starts_with(bytes, &[0xFF, 0xD8, 0xFF]) {
     >         return Some(InputFormat::Jpeg);
     >     }
     > ```
   - Lines 150–164:
     > Variant ladder: `thumb` (max_edge 400), `card` (max_edge 1080), `hero` (max_edge 1600).
   - *Observation*: Valid JPEGs in this project must match the 3-byte prefix `[0xFF, 0xD8, 0xFF]`.

### 1.3 Empirical Probes & Verbatim Tool Commands

1. **RandomUser.me Live Response & Demographic Latency**:
   - Command:
     ```bash
     node -e '
     async function test() {
       const start = Date.now();
       const [resM, resF] = await Promise.all([
         fetch("https://randomuser.me/api/?results=100&gender=male"),
         fetch("https://randomuser.me/api/?results=100&gender=female")
       ]);
       const [dataM, dataF] = await Promise.all([resM.json(), resF.json()]);
       console.log("Male count:", dataM.results.length, "Status:", resM.status);
       console.log("Female count:", dataF.results.length, "Status:", resF.status);
       console.log("Time taken (ms):", Date.now() - start);
     }
     test();'
     ```
   - Verbatim Output:
     ```
     Male count: 100 Status: 200
     Female count: 100 Status: 200
     Time taken (ms): 507
     ```

2. **Naive Sampling Collision Rate Test**:
   - Command:
     ```bash
     node -e '
     async function test() {
       const res = await fetch("https://randomuser.me/api/?results=100&gender=male");
       const data = await res.json();
       const urls = data.results.map(r => r.picture.large);
       console.log("Total photos in 100 male results:", urls.length);
       console.log("Unique photos in 100 male results:", new Set(urls).size);
     }
     test();'
     ```
   - Verbatim Output:
     ```
     Total photos in 100 male results: 100
     Unique photos in 100 male results: 63
     ```
   - *Observation*: Naively taking RandomUser's `picture.large` yields only 63 unique photos per 100 users, resulting in ~74 duplicate profile pictures across 200 users.

3. **Deterministic Portrait Reachability & Boundary Test**:
   - Command:
     ```bash
     node -e '
     async function testAll200() {
       const men = Array.from({length: 100}, (_, i) => `https://randomuser.me/api/portraits/men/${i}.jpg`);
       const women = Array.from({length: 100}, (_, i) => `https://randomuser.me/api/portraits/women/${i}.jpg`);
       const all = [...men, ...women];
       let ok = 0; fails = 0;
       for (let i = 0; i < all.length; i += 20) {
         await Promise.all(all.slice(i, i + 20).map(async (u) => {
           const res = await fetch(u, { method: "HEAD" });
           if (res.status === 200) ok++; else fails++;
         }));
       }
       console.log("Result: ok =", ok, "fails =", fails);
     }
     testAll200();'
     ```
   - Verbatim Output:
     ```
     Result: ok = 200 fails = 0
     ```

4. **Out-of-Bounds Index Probe**:
   - Command:
     ```bash
     node -e '
     async function test() {
       const res = await fetch("https://randomuser.me/api/portraits/men/100.jpg");
       console.log("Status for men/100.jpg:", res.status);
     }
     test();'
     ```
   - Verbatim Output:
     ```
     Status for men/100.jpg: 404
     ```

5. **Binary Byte & Header Inspection**:
   - Command:
     ```bash
     node -e '
     async function test() {
       const res = await fetch("https://randomuser.me/api/portraits/men/0.jpg");
       const buf = Buffer.from(await res.arrayBuffer());
       console.log("Buffer length:", buf.length);
       console.log("First 4 bytes:", buf.subarray(0, 4));
       console.log("Is JPEG:", buf[0] === 0xff && buf[1] === 0xd8 && buf[2] === 0xff);
       console.log("Last 2 bytes (EOI):", buf.subarray(buf.length - 2));
     }
     test();'
     ```
   - Verbatim Output:
     ```
     Buffer length: 3341
     First 4 bytes: <Buffer ff d8 ff e0>
     Is JPEG: true
     Last 2 bytes (EOI): <Buffer ff d9>
     ```

6. **Batch Download Speed & Payload Analysis**:
   - Command:
     ```bash
     node -e '
     async function testDownloadBatch() {
       const start = Date.now();
       const urls = Array.from({length: 20}, (_, i) => `https://randomuser.me/api/portraits/men/${i}.jpg`);
       const buffers = await Promise.all(urls.map(async (url) => {
         const res = await fetch(url);
         return Buffer.from(await res.arrayBuffer());
       }));
       console.log("Downloaded", buffers.length, "images in", Date.now() - start, "ms");
       console.log("Average size:", buffers.reduce((a, b) => a + b.length, 0) / buffers.length, "bytes");
     }
     testDownloadBatch();'
     ```
   - Verbatim Output:
     ```
     Downloaded 20 images in 173 ms
     Average size: 4822.15 bytes
     ```

---

## 2. Logic Chain

1. **Uniqueness Guarantee through Deterministic Partitioning**:
   - *Observation*: Naive queries yield only 63 unique photos per 100 records because RandomUser samples uniformly with replacement from its 100 portraits ($E[\text{unique}] \approx 63.4$).
   - *Observation*: `https://randomuser.me/api/portraits/men/{0..99}.jpg` (100 URLs) and `women/{0..99}.jpg` (100 URLs) all returned HTTP 200 OK.
   - *Inference*: By scraping 100 male demographic records and 100 female demographic records and deterministically assigning portrait indices $i \in [0..99]$ to men and $j \in [0..99]$ to women, we eliminate sampling collision entirely. Exactly 200 distinct photos are mapped to 200 distinct users with 0% duplication.

2. **Storage Key and File System Alignment**:
   - *Observation*: `infra/media-cdn/worker.mjs` enforces regex `^public\/profiles\/[a-f0-9-]{36}\/[a-f0-9-]{36}\/(thumb|card|hero)\.jpeg$`.
   - *Observation*: `backend/src/domain/media.rs` defines the `card` variant (max edge 1080px).
   - *Inference*: Local files must be saved under `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg`, where `user_id` and `asset_id` are RFC 4122 v4 UUIDs generated via `node:crypto.randomUUID()`. This guarantees that once uploaded to Cloudflare R2, the path satisfies edge CDN routing and backend media conventions without translation.

3. **Binary Image Integrity Gate**:
   - *Observation*: Backend `sniff_format` tests `starts_with(bytes, &[0xFF, 0xD8, 0xFF])`. RandomUser portraits start with `FF D8 FF E0` (SOI + APP0/JFIF) and terminate with `FF D9` (EOI).
   - *Inference*: `validateJpegBytes()` must check:
     1. Buffer size $\ge 1024$ bytes (prevents empty/corrupt files).
     2. `buffer[0..3]` matches `[0xFF, 0xD8, 0xFF]` (conforms to backend sniffer).
     3. `buffer[len-2..len]` matches `[0xFF, 0xD9]` (ensures complete, non-truncated download).
     4. SOF0/SOF2 header parsing confirms valid 128x128 dimensions.

4. **Network Resilience & Zero Extra Dependencies**:
   - *Observation*: The project uses Node.js `v24.11.1` with native ESM, `fetch`, `AbortSignal.timeout`, `node:crypto`, and `node:fs/promises`.
   - *Inference*: `scripts/lib/scraper.mjs` can be implemented entirely using standard Node built-ins without installing third-party npm packages.
   - *Inference*: Wrapping downloads in `fetchWithRetry` (10s timeout, exponential backoff with full jitter, max 3 retries, immediate abort on 404) guarantees robust execution even under spotty network conditions.

---

## 3. Caveats

1. **RandomUser.me External Dependency**:
   - *Assumption*: RandomUser.me is publicly accessible without an API key.
   - *Risk*: Temporary internet outages or DNS issues could block downloads during scraping.
   - *Mitigation*: The scraper batches requests into only two demographic calls and downloads 200 images with automatic exponential retries. Additionally, once `data/media/` is populated locally, downstream milestones (R2 upload, persona generation, and dataset export) do not need to re-scrape.
2. **Phone Number Formatting**:
   - *Assumption*: Downstream verification requires valid, unique E.164 phone numbers (`phone.size === 200` and `/^\+[1-9]\d{1,14}$/`).
   - *Observation*: RandomUser raw phone strings vary wildly across countries (e.g. Canadian letters, localized dashes).
   - *Mitigation*: The scraper normalizes phone numbers deterministically to valid E.164 strings (e.g. `+66810000001` through `+66810000200`).
3. **Existing Source Files Untouched**:
   - In accordance with explorer read-only constraints, no source files were written to `scripts/lib/` or `data/media/`. The complete reference implementation and test script are documented in `m1_scraper_analysis.md` and this handoff report.

---

## 4. Conclusion

1. **Architecture Ready**: `scripts/lib/scraper.mjs` is fully specified and designed.
2. **Photo Uniqueness Solved**: Deterministic gender partitioning (100 men `men/0..99.jpg` + 100 women `women/0..99.jpg`) guarantees 100% photo uniqueness.
3. **Local Storage Validated**: `data/media/public/profiles/{user_id}/{asset_id}/card.jpeg` satisfies all downstream R2 and CDN requirements.
4. **Binary Validation Standardized**: SOI, JFIF, and EOI checks ensure zero corrupt or truncated images are stored.
5. **Worker Assignment**: `teamwork_worker_m1` can implement `scripts/lib/scraper.mjs` directly from the reference implementation in `m1_scraper_analysis.md` §6.

---

## 5. Verification Method

To independently verify all findings and validate the scraper design:

### 5.1 Verification Test Command 1: Confirm Photo Collision in Naive Sampling vs 100% Uniqueness in Deterministic Partitioning
Run this in terminal to confirm the mathematical collision trap and deterministic fix:
```bash
node -e '
async function test() {
  const res = await fetch("https://randomuser.me/api/?results=100&gender=male");
  const data = await res.json();
  const naiveUrls = data.results.map(r => r.picture.large);
  console.log("Naive query unique count:", new Set(naiveUrls).size, "/ 100 (Expected ~63)");

  const deterministicMen = Array.from({length: 100}, (_, i) => `https://randomuser.me/api/portraits/men/${i}.jpg`);
  const deterministicWomen = Array.from({length: 100}, (_, i) => `https://randomuser.me/api/portraits/women/${i}.jpg`);
  const combined = [...deterministicMen, ...deterministicWomen];
  console.log("Deterministic partition unique count:", new Set(combined).size, "/ 200 (Expected 200)");
}
test();'
```
*Expected Result*: Naive query returns ~63 unique photos. Deterministic partition returns exactly 200 unique photos.

### 5.2 Verification Test Command 2: HTTP 200 & JPEG Magic Byte Assertion Across Boundary URLs
Run this in terminal to confirm image reachability and binary integrity:
```bash
node -e '
async function verifyImages() {
  const urls = [
    "https://randomuser.me/api/portraits/men/0.jpg",
    "https://randomuser.me/api/portraits/men/99.jpg",
    "https://randomuser.me/api/portraits/women/0.jpg",
    "https://randomuser.me/api/portraits/women/99.jpg",
  ];
  for (const url of urls) {
    const res = await fetch(url);
    if (!res.ok) throw new Error("Failed to fetch " + url);
    const buf = Buffer.from(await res.arrayBuffer());
    const isJpeg = buf[0] === 0xFF && buf[1] === 0xD8 && buf[2] === 0xFF;
    const hasEoi = buf[buf.length - 2] === 0xFF && buf[buf.length - 1] === 0xD9;
    console.log(url, "bytes:", buf.length, "valid_jpeg:", isJpeg, "has_eoi:", hasEoi);
  }
}
verifyImages();'
```
*Expected Result*: All 4 boundary URLs return valid JPEG buffers with `valid_jpeg: true` and `has_eoi: true`.

### 5.3 Verification Test Command 3: Out-of-Bounds 404 Assertion
```bash
node -e '
async function verify404() {
  const m100 = await fetch("https://randomuser.me/api/portraits/men/100.jpg");
  const w100 = await fetch("https://randomuser.me/api/portraits/women/100.jpg");
  console.log("men/100 status:", m100.status, "women/100 status:", w100.status);
}
verify404();'
```
*Expected Result*: Both return status 404.

### 5.4 Invalidation Conditions
The architecture and conclusion would be invalidated if:
1. RandomUser.me removes the static portraits `/portraits/men/` or `/portraits/women/`.
2. The Cloudflare worker regex in `infra/media-cdn/worker.mjs` is altered to reject `card.jpeg` or UUID v4 directory paths.
3. The project requires high-res images exceeding 128x128 pixels without upscaling.
