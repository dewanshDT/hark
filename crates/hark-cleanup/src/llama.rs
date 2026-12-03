use std::num::NonZeroU32;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;

use hark_core::cleanup::ChatMessage;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend as Runtime;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::{LlamaChatMessage, LlamaChatTemplate, LlamaModel};
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::token::LlamaToken;

use crate::backend::{CleanupBackend, Error, Locality, Result};

const EXTRA_TOKENS: usize = 32;
const N_CTX: u32 = 2048;
const N_BATCH: usize = 512;

/// llama.cpp initialises once per process.
fn runtime() -> Result<&'static Runtime> {
    static RUNTIME: OnceLock<std::result::Result<Runtime, String>> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            let mut rt = Runtime::init().map_err(|e| e.to_string())?;
            rt.void_logs();
            Ok(rt)
        })
        .as_ref()
        .map_err(|e| Error::Load(e.clone()))
}

/// Runs a GGUF chat model in-process with llama.cpp (Metal on macOS, CPU elsewhere).
///
/// Decoding is greedy and stops at the model's end-of-generation token. The few-shot prompt is
/// identical for every segment, so the KV cache is kept between calls and only the differing
/// tail of each prompt is evaluated.
///
/// The model and its context live on a dedicated thread that owns both, so the context can
/// borrow the model without any lifetime tricks; this handle talks to it over channels.
pub struct LlamaBackend {
    jobs: Option<Sender<Job>>,
    thread: Option<JoinHandle<()>>,
    model_id: String,
}

struct Job {
    messages: Vec<ChatMessage>,
    reply: Sender<Result<String>>,
}

impl LlamaBackend {
    /// Loads the GGUF at `path` using `threads` CPU threads (0 means up to four).
    ///
    /// The model id is the file name, which selects model-specific prompt tweaks.
    pub fn load(path: &Path, threads: usize) -> Result<Self> {
        let rt = runtime()?;
        let (jobs_tx, jobs_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let owned = path.to_path_buf();
        let thread = std::thread::Builder::new()
            .name("hark-llama".into())
            .spawn(move || serve(rt, &owned, threads, &ready_tx, &jobs_rx))
            .map_err(|e| Error::Load(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(e)) => {
                let _ = thread.join();
                return Err(e);
            }
            Err(_) => return Err(Error::Load("model thread died while loading".into())),
        }
        Ok(Self {
            jobs: Some(jobs_tx),
            thread: Some(thread),
            model_id: path
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        })
    }

    /// Overrides the model id used for prompt tweaks.
    #[must_use]
    pub fn with_model_id(mut self, id: impl Into<String>) -> Self {
        self.model_id = id.into();
        self
    }
}

impl Drop for LlamaBackend {
    fn drop(&mut self) {
        self.jobs.take();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl CleanupBackend for LlamaBackend {
    fn chat(&mut self, messages: &[ChatMessage]) -> Result<String> {
        let gone = || Error::Chat("model thread has stopped".into());
        let (reply, answer) = mpsc::channel();
        self.jobs
            .as_ref()
            .ok_or_else(gone)?
            .send(Job {
                messages: messages.to_vec(),
                reply,
            })
            .map_err(|_| gone())?;
        answer.recv().map_err(|_| gone())?
    }

    fn locality(&self) -> Locality {
        Locality::OnDevice
    }

    fn model_id(&self) -> &str {
        &self.model_id
    }
}

fn serve(
    rt: &'static Runtime,
    path: &Path,
    threads: usize,
    ready: &Sender<Result<()>>,
    jobs: &Receiver<Job>,
) {
    let load_err = |e: &dyn std::fmt::Display| Error::Load(format!("{}: {e}", path.display()));
    let model = match LlamaModel::load_from_file(rt, path, &LlamaModelParams::default()) {
        Ok(m) => m,
        Err(e) => {
            let _ = ready.send(Err(load_err(&e)));
            return;
        }
    };
    let template = match model.chat_template(None) {
        Ok(t) => t,
        Err(e) => {
            let _ = ready.send(Err(load_err(&e)));
            return;
        }
    };
    let threads = if threads == 0 {
        std::thread::available_parallelism()
            .map_or(4, usize::from)
            .min(4)
    } else {
        threads
    };
    let threads = i32::try_from(threads).unwrap_or(i32::MAX);
    let params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(N_CTX))
        .with_n_batch(N_BATCH as u32)
        .with_n_threads(threads)
        .with_n_threads_batch(threads);
    let ctx = match model.new_context(rt, params) {
        Ok(c) => c,
        Err(e) => {
            let _ = ready.send(Err(load_err(&e)));
            return;
        }
    };
    if ready.send(Ok(())).is_err() {
        return;
    }
    let mut chat = Chat {
        model: &model,
        ctx,
        cached: Vec::new(),
        template,
    };
    for job in jobs {
        let _ = job.reply.send(chat.complete(&job.messages));
    }
}

struct Chat<'m> {
    model: &'m LlamaModel,
    ctx: LlamaContext<'m>,
    cached: Vec<LlamaToken>,
    template: LlamaChatTemplate,
}

impl Chat<'_> {
    /// Evaluates `tokens[from..]`, producing logits for the last one.
    fn eval_prompt(&mut self, tokens: &[LlamaToken], from: usize) -> Result<()> {
        let mut batch = LlamaBatch::new(N_BATCH, 1);
        let mut start = from;
        while start < tokens.len() {
            let end = (start + N_BATCH).min(tokens.len());
            batch.clear();
            for (i, &t) in tokens.iter().enumerate().take(end).skip(start) {
                let pos = i32::try_from(i).map_err(chat_err)?;
                batch
                    .add(t, pos, &[0], i == tokens.len() - 1)
                    .map_err(chat_err)?;
            }
            self.ctx.decode(&mut batch).map_err(chat_err)?;
            start = end;
        }
        Ok(())
    }

    fn complete(&mut self, messages: &[ChatMessage]) -> Result<String> {
        let chat = messages
            .iter()
            .map(|m| LlamaChatMessage::new(m.role.clone(), m.content.clone()))
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(chat_err)?;
        let prompt = self
            .model
            .apply_chat_template(&self.template, &chat, true)
            .map_err(chat_err)?;

        let vocab = self.model.vocab();
        let tokens = vocab.tokenize(prompt.as_bytes(), true, true);
        let request_tokens = messages.last().map_or(0, |m| {
            vocab.tokenize(m.content.as_bytes(), false, false).len()
        });
        let max_new = request_tokens * 2 + EXTRA_TOKENS;
        if tokens.is_empty() || tokens.len() + max_new > N_CTX as usize {
            return Err(Error::Chat(format!(
                "prompt of {} tokens does not fit the {N_CTX}-token context",
                tokens.len()
            )));
        }

        // Keep at least one token to evaluate so there are logits to sample from.
        let mut reused = self
            .cached
            .iter()
            .zip(&tokens)
            .take_while(|(a, b)| a == b)
            .count()
            .min(tokens.len() - 1);
        let trimmed = u32::try_from(reused)
            .ok()
            .and_then(|p| self.ctx.clear_kv_cache_seq(Some(0), Some(p), None).ok())
            .unwrap_or(false);
        if !trimmed {
            self.ctx.clear_kv_cache();
            reused = 0;
        }
        self.cached.clear();
        self.eval_prompt(&tokens, reused)?;
        self.cached.extend_from_slice(&tokens);

        let vocab = self.model.vocab();
        let mut sampler = LlamaSampler::greedy();
        let mut out = Vec::new();
        let mut batch = LlamaBatch::new(1, 1);
        let first_pos = i32::try_from(tokens.len()).map_err(chat_err)?;
        let mut idx = -1;
        for pos in (first_pos..).take(max_new) {
            let token = sampler.sample(&self.ctx, idx);
            if vocab.is_eog(token) {
                break;
            }
            out.extend(vocab.token_to_piece(token, false, None));
            batch.clear();
            batch.add(token, pos, &[0], true).map_err(chat_err)?;
            self.ctx.decode(&mut batch).map_err(chat_err)?;
            self.cached.push(token);
            idx = 0;
        }
        Ok(String::from_utf8_lossy(&out).into_owned())
    }
}

fn chat_err(e: impl std::fmt::Display) -> Error {
    Error::Chat(e.to_string())
}
