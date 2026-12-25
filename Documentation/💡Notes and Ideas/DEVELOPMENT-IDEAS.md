# Development ideas — CONTROL.YoControl

These are directions that the code and comments show. They are not a plan. Plans live only in the root `roadmap.htm`.

- **A real model in stage 6.** The prompt is already built by `build_llm_prompt` (`SRC/050_core_reasoning_and_response_llm/mod.rs:160`). `llm_generate` is the one place to replace.
- **A recognizer and a synthesizer as plugins.** The voice hub has a plugin interface (`SRC/src/voice_hub.rs:47`). Today it holds one tone generator.
- **Stages that can be checked alone.** Each stage has a header with its contract. A new idea goes into one stage and its tests.
- **CEPO rack commands.** The pipeline can already publish `APK.audio/Cepo/<unit>/<command>/Set`. A consumer does not exist yet.
- **Database questions.** Stage 4 declares `CMD_DB_QUERY`. Nothing dispatches it, and the code says so.
