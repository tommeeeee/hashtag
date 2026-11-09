# Security & Secrets Protection Policy

1. **Strictly Forbidden to Read Environment Secrets:**
   - NEVER call `read_file` on any `.env`, `.env.*`, or secret files.
   - NEVER use commands (e.g. `cat`, `grep`, `printenv`) to inspect `.env` contents.

2. **No Secret Ingestion:**
   - Do not print, embed, or expose API keys, passwords, or tokens in chat messages, artifacts, or transcripts.
   - If configuration values are required, request the user to provide or update them directly, or only verify the presence of variable names.

