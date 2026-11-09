Refactor the `mobile/` codebase to establish foundational architecture: remove duplicate screen files, decouple platform-specific storage from API communication, extract design tokens, and build reusable UI primitives using StyleSheet. Modularization of large screen components and migration to expo-router are deferred.

Working directory: /Users/nammon/Documents/ChatGPT/New project/hastag
Integrity mode: development

## Requirements

### R1. Duplicate Screen File Cleanup
Remove the duplicate file `mobile/src/screens/SocialScreen 2.tsx`.

### R2. Platform Storage Abstraction
Decouple persistent storage from web-specific global objects (`localStorage`, `window`) in `mobile/src/lib/api.ts` by creating a platform-aware storage abstraction (`platform/storage`) that supports web environments and native persistent storage without breaking synchronous token retrieval or existing authentication flows.

### R3. Centralized Design Tokens and Responsive Breakpoint Hook
Relocate styling tokens from `mobile/src/lib/theme.ts` into a structured `src/design/` module (colors, typography, spacing, radius, breakpoints). Implement a responsive `useBreakpoint()` hook based on window dimensions to support adaptive layouts across screen sizes.

### R4. Shared UI Primitives
Implement reusable primitive UI components (such as `Button`, `Text`, `Card`, `Input`) using React Native primitives (`View`, `Text`, `Pressable`) and `StyleSheet` with design tokens. UI primitives must remain decoupled from domain/business logic and API calls.

## Acceptance Criteria

### File Hygiene & Storage
- [ ] `mobile/src/screens/SocialScreen 2.tsx` no longer exists in the repository.
- [ ] `mobile/src/lib/api.ts` does not directly reference `window.localStorage` without an abstracted platform storage layer.
- [ ] Authentication token storage persists correctly across web and native platforms.

### Design System & Primitives
- [ ] Design tokens reside under `mobile/src/design/` and define standard colors, spacing, typography, and breakpoint values.
- [ ] A `useBreakpoint()` hook is available and returns breakpoint categories (e.g. sm, md, lg) based on window dimensions.
- [ ] Base UI primitive components (`Button`, `Text`, `Card`, `Input`) are implemented under `mobile/src/ui/` styled with `StyleSheet` and design tokens.
- [ ] Screen modularization (`SocialScreen.tsx`, `DiscoverScreen.tsx`) and `expo-router` installation are deferred to subsequent phases.

### Verification
- [ ] Running `npm --prefix mobile run typecheck` exits with code 0 and reports no TypeScript errors.
- [ ] Existing Playwright test suites execute and pass without regressions.
