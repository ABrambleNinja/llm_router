llm_router
==========

A simple, minimal router for OpenAI-compatible APIs.

# Motivation

I wanted a simple way to use different upstream LLM API servers across multiple
applications without having to configure each upstream provider for each
application. 

I had tried out LiteLLM and found that it wasn't quite right for my use case. It
would sometimes error if the upstream server returned data in a format that was
not exactly what it expected, and it was harder to deploy.

I figured it would be easy and fun to build this, so I did.

# Features

- Single binary (easy deployment)
- Custom models with per-provider parameter overrides
- Admin interface with ability to refresh upstream model lists
- Assumes very little of upstream server response format; it just forwards
  everything to the downstream user.

# License

See [LICENSE](LICENSE).

# AI Usage

This was built without significant LLM assistance.
