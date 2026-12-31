#!/bin/sh
# Needs an empty pgvector database in DATABASE_URL, plus cargo, python3 and psql.
set -eu
cd "$(dirname "$0")/.."
cargo build --quiet

python3 tests/mock_ai.py 9999 chat-key /chat/completions & CHAT=$!
python3 tests/mock_ai.py 9998 embed-key /embeddings & EMBED=$!
OPENAI_API_KEY=chat-key OPENAI_BASE_URL=http://127.0.0.1:9999/v1 OPENAI_MODEL=test-model \
EMBEDDING_API_KEY=embed-key EMBEDDING_BASE_URL=http://127.0.0.1:9998/v1 EMBEDDING_MODEL=test-embed \
    "${CARGO_TARGET_DIR:-target}/debug/stocktracker" & APP=$!
trap 'kill $CHAT $EMBED $APP 2>/dev/null || true' EXIT

python3 tests/e2e.py

# A clean exit on SIGTERM, which is how Kubernetes stops a pod.
kill -TERM $APP
wait $APP
echo "ok: shuts down on SIGTERM"
