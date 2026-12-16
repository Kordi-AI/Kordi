# Model catalog

`catalog.json` is Kordi's model catalog: every provider bundled with the OMP route worker
(`@oh-my-pi/pi-catalog@18.22.2`) with its id, display name, default model, endpoint, auth
method, login policy, text-model ids and per-model thinking efforts, plus Kordi's curated
choices from `curated.json`. For OpenAI, ChatGPT and Anthropic, every text model the newer
pi-catalog (`@kordi/codex-catalog` in the worker, currently 19.6.1) has and 18.22.2 lacks is
taken from the newer catalog, so bumping it alone surfaces a new model. The worker keeps the
18.x transports for saved Gemini CLI and Google Antigravity accounts.

The same file is bundled with the desktop and web app, the iPhone app, the cloud server and the
cloud runner, so every client can render and send without a network call. It also lists
login-only providers that OMP omits from its bundled model-provider list but that add accounts
for a listed provider (currently `openai-codex-device`, which stores its credential as
`openai-codex`); these rows have no models.

## Curated overlay

`curated.json` holds the only choices Kordi makes about models:

- `exposeEfforts`: the efforts Kordi offers. An effort a provider lists outside it (such as
  ChatGPT's `ultra` and `persistent`) is never shown.
- Per curated provider (`openai`, `openai-codex`, `anthropic`):
  - `defaultModel`: the model a provider opens on. GPT-6.2 Sol and Claude Sonnet 5.5.
  - `order`: the offered models in picker order.
  - `families`: anchored patterns with `line` and `version` groups, and the efforts a family
    model gets when nothing else names them. A model outside `order` is offered only when a
    rule matches it and it is newer than every curated model of the same line, after the
    curated ones, newest first. Older, dated, preview and variant ids (`-pro`, `-healthcare`,
    daybreak, GPT-5.5, Claude Opus 4) stay hidden. A new model is never the default.

The generator fails when `order` names a model OMP does not list for that provider.

## Schema 2

The catalog adds these fields over the first schema; readers of the first schema keep working.

| Field | Meaning |
| --- | --- |
| `schema` | `2`. A reader refuses a newer schema and falls back to its bundled copy. |
| `version` | Content hash of the rest of the file, also the served `ETag`. |
| `sources` | The pi-catalog versions the file was built from. |
| `exposeEfforts` | From the overlay. |
| `providers[].models` | For a curated provider, only the offered models, in picker order. |
| `providers[].defaultModel` | For a curated provider, Kordi's default. |
| `providers[].order` | Curated providers only: the curated order; an offered model outside it is new. |
| `providers[].families` | Curated providers only: `{ match, thinking }`, with `thinking` a profile id. |
| `providers[].listing` | Curated providers only: `{ closed: true }`, so an account listing hides models it omits. |
| `providers[].modelInfo` | Curated providers only: `{ name, context, maxOutput, input }` per offered model, for that route (ChatGPT and the API differ). |

`modelThinking` keeps efforts for every OMP text model of a provider, offered or not, so a
chat still on an older model keeps its effort steps.

## Serving and account listings

- The cloud server embeds this file and serves it at `/v1/cloud/model-catalog` and at the older
  `/v1/cloud/agent-provider-auth/catalog`, with its `version` as a strong `ETag`. Clients keep
  the last served copy on the device and revalidate it at launch, after sign-in and every six
  hours.
- `GET /v1/cloud/agent-provider-auth/accounts/{snapshotId}/models` answers with one hosted
  account's models and remaining usage. The route worker reads them with the account's own
  credential through OMP's discovery and usage readers (`POST /models`, `POST /usage`). The
  server caches each reading for 15 minutes, serves it as stale for up to 24 hours, and does not
  retry a failed read for 30 seconds. `kordi-model-catalog` (`shared/rust/model-catalog`)
  merges the listing with this catalog. Without a listing, the catalog's own curated set stands in.
  Empty discovery results count as failed reads because some adapters normalize malformed
  responses to empty arrays. A successful nonempty listing can still hide every curated row.
  Usage and model reads fail independently. A key is billed per use and supplies no quota.
- Route tests for a new OpenAI, ChatGPT or Claude family model check that the account lists
  the requested ID and use the newest curated sibling's transport. A new Gemini model uses
  the Google default transport after the same listing check. A listing never sets an endpoint.
- The cloud runner reads each route's context and output limits and Kordi's defaults from this
  file, so a model the runtime's pinned catalog does not know yet still runs with its real
  limits.
- Local agent runtimes on the Mac keep their own model lists and are never filtered against
  this catalog.

## Regenerating

The file is produced by `experiments/omp-provider-routing/export-catalog.ts` from
`bundledProviderCatalog()` in `live-server.ts`, the installed pi-catalog packages and
`curated.json`:

```sh
cd experiments/omp-provider-routing
bun install
bun run export-catalog
```

Commit the result. `catalog-sync.test.ts` rebuilds the catalog in memory and fails if it no
longer matches this file. The `Model catalog refresh` workflow runs daily: when npm has a newer
`@oh-my-pi/pi-catalog`, it bumps the worker's newer-descriptor source, regenerates this file,
runs the worker tests and opens a pull request. The OMP runtime packages in
`shared/omp-runtime` are bumped by hand, because they need license evidence.

## Endpoint

Each provider has top-level `baseUrl` and `api` (both `string | null`): the base URL and OMP
transport `api` kind (for example `openai-completions`, `anthropic-messages`) that a claimed
credential for the row is used against. They come from the provider's default bundled text
model (for a login-only row, from the provider it stores credentials under). `baseUrl` is
`null` when OMP only has a template (such as a `{region}` or `<account>` placeholder) or a
non-https scheme, so no client or runner ever guesses a host. The hosted worker stamps the same
pair onto claimed login material, replacing it with a login-chosen endpoint (a custom base
URL, region, or enterprise domain) only when that endpoint passes the worker's outbound guard.

## Source of truth

This catalog is the source of truth for OMP provider IDs, display names, model IDs, Kordi's
offered models and defaults, and auth methods (`kind`, `acceptsApiKey`, `instructions`,
`authUrl`, `placeholder`, `envVars`) across Kordi clients. Kordi's own local provider definitions
should not redeclare or override any of that — they only add Kordi-specific concerns on top: saved accounts (credentials, profiles) and
interactive sign-in adapters (OAuth flows, paste-key UI) that drive the auth method this catalog
already describes.

## Model thinking

Thinking efforts are stored once per distinct setting. The top-level `thinkingProfiles` maps a
profile id (`p1`, `p2`, ..., assigned by first appearance in provider then model order, so
regeneration is stable) to `{ "efforts": string[], "defaultLevel"?: string }`. Each provider's
`modelThinking` maps a model ID to one of those profile ids. `efforts` lists the efforts OMP
supports for the model (least to most intensive, from `minimal`, `low`, `medium`, `high`,
`xhigh`, `max`; never empty), read with `getSupportedEfforts()` from the bundled model metadata;
`defaultLevel` is OMP's default effort when the model declares one. Every OMP text model of the
provider that has a controllable effort appears, including models a curated provider no longer
offers; a model absent from `modelThinking` has no effort control. `off` is never listed.
Login-only rows have an empty object. Family rules name a profile the same way.

## Login policy

Each provider carries a `login` object projected from OMP's compiled auth policy
(`@oh-my-pi/pi-catalog/compat/rules.json`, `.auth.providers`) by
`experiments/omp-provider-routing/login-policy.ts`. Clients use it to present the provider's
own sign-in steps; the hosted worker's `/login/*` routes (`login-sessions.ts`) run them.

| Field | Meaning |
| --- | --- |
| `kind` | `api-key`, `oauth-code`, `device-code`, `custom`, or `env-only` (OMP declares no login rule and reads a key from the environment; hosted Kordi accepts a pasted key). |
| `name` | OMP policy display name. |
| `instructions` | Instructions from the `api-key`, `oauth-code`, or `device-code` rule, or `null`. Device-code text keeps the literal `{user_code}` placeholder. |
| `prompt` | `api-key` prompt, or `null`. |
| `placeholder` | `api-key` input placeholder, or `null`. |
| `authUrl` | `api-key` console page, or `null`. |
| `validates` | The `api-key` rule probes the provider before accepting the key. |
| `pasteKey` | The `oauth-code` rule also accepts a pasted API key in place of a code. |
| `manualOnly` | The `oauth-code` rule never listens for a loopback callback. |
| `callbackPort` | `oauth-code` loopback callback port, or `null`. |
| `callbackPath` | `oauth-code` loopback callback path (such as `/auth/callback`), or `null` for manual-only and other kinds. |
| `hook` | OMP hook that implements a `custom` login, or `null`. |
| `apiKeyFormat` | `bearer` or `structured`, or `null`. |
| `envVars` | Environment variables OMP reads for the provider. |
| `storeCredentialsAs` | Provider ID the credential is stored under when it differs from the login ID, or `null`. |
| `acceptsApiKeyMethod` | The provider also takes a pasted API key (`method: "api-key"` on the worker's `/login/start`): always for `api-key`; for `env-only` when `envVars` is non-empty and the provider does not authenticate natively (AWS credential chains for Bedrock); and for `oauth-code`, `device-code`, or `custom` when `pasteKey` is true or an `envVars` entry ends in `_API_KEY`. |

`acceptsApiKeyMethod` is one shared rule (`acceptsHostedApiKey` in `login-policy.ts`). The
worker's `/login/start` and `/validate-key` enforce it, and the catalog derives `auth.acceptsApiKey`
from it (always equal) and `auth.kind` from the login kind, with `env-only` shown as `api-key`
when the rule accepts a key and `native` otherwise. Every provider's `login` object has the same
16 keys.

The projection never copies client IDs, client secrets, token or refresh endpoints,
credential maps, or userinfo settings from the compiled rule.

This file contains no credentials. `export-catalog.ts` asserts that no string value in the
output looks like an embedded API key or token before writing it.

## English-only display text

`catalog-builder.ts` strips non-Latin-script parenthetical and trailing segments from
`name`, `auth.name`, `auth.instructions`, `auth.placeholder`, `login.name`,
`login.instructions`, `login.prompt`, and `login.placeholder` (for example, an upstream
display name that ends in a parenthesized native-script alias has that alias segment
removed here), falling back to the provider id if that would empty a value. This keeps the
checked-in snapshot compliant with the repository's English-only rule
(`scripts/check-english-only-diff.sh`) without touching provider ids, models, or auth
mechanics, which are passed through unchanged.
