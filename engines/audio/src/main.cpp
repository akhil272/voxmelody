// Reads JSON request lines on stdin and writes JSON events to stdout.
// Music is one request, then the engine exits and returns all memory to the computer. Speech keeps
// the model loaded for the next sentence and exits when the app closes the input.

#include "audiocpp.h"
#include "ggml-backend.h"
#include "yyjson.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <mutex>
#include <optional>
#include <random>
#include <string>
#include <thread>
#include <vector>

#ifdef _WIN32
#  include <windows.h>
#endif

namespace fs = std::filesystem;

#ifdef _WIN32
static const char * GPU_BACKEND = "vulkan";
static const char * GPU_REGISTRY = "Vulkan";
#else
static const char * GPU_BACKEND = "metal";
static const char * GPU_REGISTRY = "MTL";
#endif

static const char * FAMILY_MAGENTA   = "magenta_realtime_2";
static const char * FAMILY_HEARTMULA = "heartmula";
static const char * FAMILY_ZONOS3    = "zonos3";
static const char * FAMILY_QWEN3_TTS = "qwen3_tts";
static const char * FAMILY_INDEX_TTS2 = "index_tts2";
static const char * FAMILY_QWEN3_ASR = "qwen3_asr";
static const char * FAMILY_MOSSFORMER2 = "mossformer2";
static const char * FAMILY_VOICE_ISOLATOR = "voice_isolator";
static const char * FAMILY_VIBEVOICE = "vibevoice";
static const char * FAMILY_MOSS_TTSD = "moss_ttsd";
// Speakers one conversation can hold.
static const size_t MAX_SPEAKERS = 4;
static const char * QWEN_NEUTRAL     = "Speak in a neutral, natural tone.";
static const int    CHANNELS         = 2;
static const uint32_t MAX_RANDOM_SEED  = 0x7fffffff;

static const float MAX_PROGRESS            = 0.99f;
static const float CREEP_RATE              = 0.02f;
static const auto  CREEP_INTERVAL          = std::chrono::seconds(2);
static const float MAGENTA_DECODE_SECONDS  = 0.16f;
static const float HEARTMULA_PIECE_SECONDS = 29.76f;
static const float HEARTMULA_COMPOSE_SHARE = 1.3f;

// Progress may be sent from another thread, so whole lines are written one at a time.
static void emit(const std::string & json) {
    static std::mutex           mutex;
    std::lock_guard<std::mutex> lock(mutex);
    std::cout << json << std::endl;
}

static int fail(const char * code) {
    emit(std::string("{\"event\":\"error\",\"code\":\"") + code + "\"}");
    return 1;
}

// The runtime's own reason goes to stderr, which only a developer sees.
static int fail_runtime(const char * code) {
    std::cerr << audiocpp_last_error() << std::endl;
    return fail(code);
}

static std::string quote(const std::string & text) {
    yyjson_mut_doc * doc = yyjson_mut_doc_new(nullptr);
    yyjson_mut_doc_set_root(doc, yyjson_mut_strncpy(doc, text.data(), text.size()));
    char *      json = yyjson_mut_write(doc, 0, nullptr);
    std::string out  = json ? json : "\"\"";
    free(json);
    yyjson_mut_doc_free(doc);
    return out;
}

// Progress comes from the runtime's own log of finished work, since a run has no callback.
// Where the log is silent for minutes, the value creeps toward the next step but never reaches it.
struct Progress {
    struct Step {
        std::string marker;
        float       weight;
    };

    std::vector<Step> steps;
    float             total  = 1;
    float             done   = 0;
    float             shown  = 0;
    int               last   = -1;
    size_t            passed = 0;
    std::mutex        mutex;

    void show(float value) {
        shown           = std::min(MAX_PROGRESS, std::max(shown, value));
        const int point = (int) (1000 * shown);
        if (point != last) {
            last = point;
            emit("{\"event\":\"progress\",\"value\":" + std::to_string(point / 1000.0) + "}");
        }
    }

    void on_text(const char * text) {
        std::lock_guard lock(mutex);
        for (size_t i = 0; i < steps.size(); i++) {
            if (std::strstr(text, steps[i].marker.c_str())) {
                done += steps[i].weight;
                passed = std::max(passed, i);
                show(done / total);
                return;
            }
        }
    }

    void creep() {
        std::lock_guard lock(mutex);
        const float next = (done + steps[passed].weight) / total;
        show(shown + (next - shown) * CREEP_RATE);
    }
};

static void on_log(audiocpp_log_level, const char * text, void * data) {
    static_cast<Progress *>(data)->on_text(text);
}

// Moves the bar during long silent steps until the run ends.
class Creeper {
  public:
    explicit Creeper(Progress * progress) :
        thread_([this, progress] {
            std::unique_lock lock(mutex_);
            while (!stop_) {
                if (!wake_.wait_for(lock, CREEP_INTERVAL, [this] { return stop_; })) {
                    progress->creep();
                }
            }
        }) {}

    ~Creeper() {
        {
            std::lock_guard lock(mutex_);
            stop_ = true;
        }
        wake_.notify_one();
        thread_.join();
    }

  private:
    std::mutex              mutex_;
    std::condition_variable wake_;
    bool                    stop_ = false;
    std::thread             thread_;
};

// Index of the largest GPU that can hold the model, or -1 for the CPU.
// The app holds stdin open while it runs. When it closes, the app is gone,
// so the engine stops at once instead of holding memory.
static void exit_with_app() {
    std::thread([] {
        std::string rest;
        while (std::getline(std::cin, rest)) {
        }
        std::_Exit(1);
    }).detach();
}

static int find_gpu(size_t needed, std::string * name) {
    int    best = -1, index = 0;
    size_t best_memory = needed;
    for (size_t i = 0; i < ggml_backend_dev_count(); i++) {
        ggml_backend_dev_t dev = ggml_backend_dev_get(i);
        if (std::strcmp(ggml_backend_reg_name(ggml_backend_dev_backend_reg(dev)), GPU_REGISTRY) != 0) {
            continue;
        }
        const int position = index++;
        if (ggml_backend_dev_type(dev) != GGML_BACKEND_DEVICE_TYPE_GPU) {
            continue;
        }
        size_t free_memory = 0, total = 0;
        ggml_backend_dev_memory(dev, &free_memory, &total);
        if (total >= best_memory) {
            best        = position;
            best_memory = total;
            *name       = ggml_backend_dev_description(dev);
        }
    }
    return best;
}

// Small helper files are unpacked beside the model, never on the system drive.
static bool use_cache(const fs::path & folder) {
    std::error_code error;
    fs::create_directories(folder, error);
    if (error) {
        return false;
    }
#ifdef _WIN32
    const std::wstring path = folder.wstring();
    return SetEnvironmentVariableW(L"TMP", path.c_str()) && SetEnvironmentVariableW(L"TEMP", path.c_str());
#else
    return setenv("TMPDIR", folder.u8string().c_str(), 1) == 0;
#endif
}

// Raw interleaved stereo float32; the app finishes the track.
static bool write_audio(const fs::path & path, const float * samples, size_t frames, int channels) {
    std::vector<float> stereo(frames * CHANNELS);
    for (size_t i = 0; i < frames; i++) {
        stereo[i * 2]     = samples[i * channels];
        stereo[i * 2 + 1] = samples[i * channels + (channels > 1 ? 1 : 0)];
    }
    std::ofstream file(path, std::ios::binary);
    file.write(reinterpret_cast<const char *>(stereo.data()), (std::streamsize) (stereo.size() * sizeof(float)));
    file.close();
    return file.good();
}

struct Handles {
    audiocpp_registry * registry = nullptr;
    audiocpp_model *    model    = nullptr;
    audiocpp_session *  session  = nullptr;
    audiocpp_request *  request  = nullptr;
    audiocpp_result *   result   = nullptr;
    audiocpp_options *  options  = nullptr;

    ~Handles() {
        audiocpp_result_free(result);
        audiocpp_request_free(request);
        audiocpp_session_free(session);
        audiocpp_options_free(options);
        audiocpp_model_free(model);
        audiocpp_registry_free(registry);
    }
};

static int compose(yyjson_val * root) {
    const auto text = [root](const char * key) {
        const char * value = yyjson_get_str(yyjson_obj_get(root, key));
        return std::string(value ? value : "");
    };
    const std::string family  = text("family");
    const std::string file    = text("file");
    const std::string prompt  = text("prompt");
    const std::string lyrics  = text("lyrics");
    const std::string output  = text("output");
    const fs::path    models  = fs::u8path(text("models"));
    const int         seconds = yyjson_get_int(yyjson_obj_get(root, "seconds"));
    const bool        song    = family == FAMILY_HEARTMULA;
    if (text("op") != "compose" || (family != FAMILY_MAGENTA && !song) || file.empty() || prompt.empty() ||
        output.empty() || seconds < 1 || (song && lyrics.empty())) {
        return fail("request");
    }
    if (!use_cache(models / "cache")) {
        return fail("output");
    }

    Progress progress;
    if (song) {
        // Composing takes about as long as decoding 1.3 of the half-minute pieces that follow it.
        const float pieces = std::ceil(seconds / HEARTMULA_PIECE_SECONDS);
        progress.steps     = { { "heartmula.mula_release", pieces * HEARTMULA_COMPOSE_SHARE }, { "heartcodec.conditioning.graph_buffer_mb 0", 1.0f } };
        progress.total     = pieces * (1 + HEARTMULA_COMPOSE_SHARE);
    } else {
        // Each logged decode is four codec frames of 40 ms.
        progress.steps = { { "magenta_realtime_2.codec.decode_ms", 1.0f } };
        progress.total = seconds / MAGENTA_DECODE_SECONDS;
    }
    audiocpp_log_set(on_log, &progress);
    std::optional<Creeper> creeper;
    if (song) {
        creeper.emplace(&progress);
    }

    Handles handles;
    if (audiocpp_registry_create(nullptr, &handles.registry) != AUDIOCPP_OK) {
        return fail_runtime("engine");
    }
    // Backends are loaded by now: libraries are never searched for in the models folder.
    std::error_code error;
    fs::current_path(models, error);
    if (error || !fs::exists(file, error)) {
        return fail("model");
    }

    std::string gpu_name;
    const bool  cpu_only = yyjson_get_bool(yyjson_obj_get(root, "cpuOnly"));
    const int   gpu      = cpu_only ? -1 : find_gpu((size_t) yyjson_get_uint(yyjson_obj_get(root, "graphicsMemory")), &gpu_name);
    emit("{\"event\":\"device\",\"gpu\":" + (gpu >= 0 ? quote(gpu_name) : std::string("null")) + "}");

    audiocpp_model_config config = { family.c_str(), nullptr, nullptr, nullptr };
    if (audiocpp_model_load(handles.registry, file.c_str(), &config, nullptr, &handles.model) != AUDIOCPP_OK) {
        return fail_runtime("model");
    }
    // The app sets threads from the load setting; half the logical cores otherwise.
    const int64_t           asked   = yyjson_get_int(yyjson_obj_get(root, "threads"));
    const int               threads = asked > 0 ? (int) asked : (int) std::max(1u, std::thread::hardware_concurrency() / 2);
    audiocpp_backend_config backend = { gpu >= 0 ? GPU_BACKEND : "cpu", std::max(gpu, 0), threads };
    handles.options                 = audiocpp_options_create();
    if (song) {
        // Keeps graphics memory to what the current step needs.
        audiocpp_options_set(handles.options, "heartmula.mem_saver", "true");
    }
    if (audiocpp_session_create(handles.model, "gen", "offline", &backend, handles.options, &handles.session) != AUDIOCPP_OK) {
        return fail_runtime("engine");
    }

    handles.request = audiocpp_request_create();
    const std::string length = std::to_string(seconds);
    // Without a seed every track is new. Some families take only unsigned seeds.
    yyjson_val *      seed   = yyjson_obj_get(root, "seed");
    const std::string number = std::to_string(yyjson_is_uint(seed) ? yyjson_get_uint(seed) : std::random_device()() & MAX_RANDOM_SEED);
    if (song) {
        // HeartMuLa sings the text and reads the description as comma-separated tags.
        audiocpp_request_set_text(handles.request, lyrics.c_str(), nullptr);
        audiocpp_request_set_option(handles.request, "tags", prompt.c_str());
    } else {
        audiocpp_request_set_text(handles.request, prompt.c_str(), nullptr);
    }
    audiocpp_request_set_option(handles.request, "duration_sec", length.c_str());
    audiocpp_request_set_option(handles.request, "seed", number.c_str());
    if (audiocpp_session_run(handles.session, handles.request, &handles.result) != AUDIOCPP_OK) {
        return fail_runtime("engine");
    }

    const float * samples  = nullptr;
    size_t        frames   = 0;
    int           rate     = 0;
    int           channels = 0;
    if (audiocpp_result_audio(handles.result, &samples, &frames, &rate, &channels) != AUDIOCPP_OK || !frames || channels < 1) {
        return fail("engine");
    }
    if (!write_audio(fs::u8path(output), samples, frames, channels)) {
        return fail("output");
    }
    emit("{\"event\":\"done\",\"rate\":" + std::to_string(rate) + "}");
    return 0;
}

// A loaded speech model, kept between sentences while its settings stay the same.
struct Speaker {
    std::string key;
    Handles     handles;
};

static std::vector<float> read_floats(const fs::path & path) {
    std::ifstream      file(path, std::ios::binary | std::ios::ate);
    std::vector<float> samples;
    if (!file) {
        return samples;
    }
    const auto bytes = (size_t) file.tellg();
    samples.resize(bytes / sizeof(float));
    file.seekg(0);
    file.read(reinterpret_cast<char *>(samples.data()), (std::streamsize) (samples.size() * sizeof(float)));
    return samples;
}

// One sentence. ZONOS3 speaks in a preset voice's embedding or the voice of a reference recording;
// Qwen3-TTS in a built-in voice with an optional instruction; IndexTTS2 in the voice of a reference
// recording, with an optional emotion.
static int speak_one(yyjson_val * root, std::optional<Speaker> & loaded) {
    const auto text = [root](const char * key) {
        const char * value = yyjson_get_str(yyjson_obj_get(root, key));
        return std::string(value ? value : "");
    };
    const std::string family    = text("family");
    const std::string file      = text("file");
    const std::string script    = text("text");
    const std::string voice     = text("voice");
    const std::string output    = text("output");
    const std::string reference = text("reference");
    const fs::path    models    = fs::u8path(text("models"));
    const bool        zonos     = family == FAMILY_ZONOS3;
    const bool        qwen      = family == FAMILY_QWEN3_TTS;
    const bool        index     = family == FAMILY_INDEX_TTS2;
    if ((!zonos && !qwen && !index) || file.empty() || script.empty() || output.empty() ||
        (zonos && voice.empty() == reference.empty()) || (index && reference.empty())) {
        return fail("request");
    }
    if (!use_cache(models / "cache")) {
        return fail("output");
    }

    // The runtime logs nothing per chunk, so the bar creeps until the speech is done.
    Progress progress;
    progress.steps = { { "speech_done", 1.0f } };
    audiocpp_log_set(on_log, &progress);
    Creeper creeper(&progress);

    std::error_code error;
    fs::current_path(models, error);
    if (error || !fs::exists(fs::u8path(file), error)) {
        return fail("model");
    }
    if ((!voice.empty() && zonos && !fs::exists(fs::u8path(voice), error)) ||
        (!reference.empty() && !fs::exists(fs::u8path(reference), error))) {
        return fail("voice");
    }
    const int64_t asked   = yyjson_get_int(yyjson_obj_get(root, "threads"));
    const int     threads = asked > 0 ? (int) asked : (int) std::max(1u, std::thread::hardware_concurrency() / 2);
    // ZONOS3 stays on the processor, which keeps the graphics card free for music. The larger
    // expressive models use the card when it can hold them, unless the app says not to.
    std::string gpu_name;
    const bool  cpu_only = zonos || yyjson_get_bool(yyjson_obj_get(root, "cpuOnly"));
    const int   gpu      = cpu_only ? -1 : find_gpu((size_t) yyjson_get_uint(yyjson_obj_get(root, "graphicsMemory")), &gpu_name);
    const std::string key = family + "|" + file + "|" + std::to_string(gpu) + "|" + std::to_string(threads);

    if (!loaded || loaded->key != key) {
        loaded.reset();
        loaded.emplace();
        loaded->key       = key;
        Handles & handles = loaded->handles;
        if (audiocpp_registry_create(nullptr, &handles.registry) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("engine");
        }
        audiocpp_model_config config = { family.c_str(), nullptr, nullptr, nullptr };
        if (audiocpp_model_load(handles.registry, file.c_str(), &config, nullptr, &handles.model) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("model");
        }
        audiocpp_backend_config backend = { gpu >= 0 ? GPU_BACKEND : "cpu", std::max(gpu, 0), threads };
        handles.options                 = audiocpp_options_create();
        if (index) {
            // Releases each stage's graphics memory once it is done, so it fits a 6 GB card.
            audiocpp_options_set(handles.options, "index_tts2.mem_saver", "true");
        }
        const char * task = index ? "clon" : "tts";
        if (audiocpp_session_create(handles.model, task, "offline", &backend, handles.options, &handles.session) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("engine");
        }
    }
    emit("{\"event\":\"device\",\"gpu\":" + (gpu >= 0 ? quote(gpu_name) : std::string("null")) + "}");

    Handles & handles = loaded->handles;
    audiocpp_result_free(handles.result);
    handles.result = nullptr;
    audiocpp_request_free(handles.request);
    handles.request = audiocpp_request_create();
    audiocpp_request_set_text(handles.request, script.c_str(), nullptr);
    yyjson_val *      seed   = yyjson_obj_get(root, "seed");
    const std::string number = std::to_string(yyjson_is_uint(seed) ? yyjson_get_uint(seed) : std::random_device()() & MAX_RANDOM_SEED);
    audiocpp_request_set_option(handles.request, "seed", number.c_str());
    const std::string instruct = text("instruct");
    if (!reference.empty()) {
        const std::vector<float> samples = read_floats(fs::u8path(reference));
        const int64_t            rate    = yyjson_get_int(yyjson_obj_get(root, "referenceRate"));
        if (samples.empty() || rate <= 0) {
            return fail("voice");
        }
        audiocpp_request_set_voice_audio(handles.request, samples.data(), samples.size(), (int) rate, 1);
    }
    if (zonos) {
        if (reference.empty()) {
            audiocpp_request_set_option(handles.request, "speaker_embedding_file", voice.c_str());
        }
        // Zero leaves the model's own pace.
        const double rate = yyjson_get_num(yyjson_obj_get(root, "speakingRate"));
        if (rate > 0) {
            const std::string bytes = std::to_string(rate);
            audiocpp_request_set_option(handles.request, "speaking_rate_bps", bytes.c_str());
        }
    } else if (qwen && voice.empty()) {
        // VoiceDesign: the description is the voice.
        if (instruct.empty()) {
            return fail("request");
        }
        audiocpp_request_set_option(handles.request, "instruct", instruct.c_str());
    } else if (qwen) {
        audiocpp_request_set_option(handles.request, "voice_id", voice.c_str());
        // Without an instruction the model sometimes starts with laughter, so a neutral one is the default.
        audiocpp_request_set_option(handles.request, "instruct", instruct.empty() ? QWEN_NEUTRAL : instruct.c_str());
    } else {
        const std::string emotion = text("emotion");
        if (!emotion.empty()) {
            audiocpp_request_set_option(handles.request, "emotion_vector", emotion.c_str());
            const std::string alpha = std::to_string(yyjson_get_num(yyjson_obj_get(root, "intensity")));
            audiocpp_request_set_option(handles.request, "emotion_alpha", alpha.c_str());
        }
    }
    if (audiocpp_session_run(handles.session, handles.request, &handles.result) != AUDIOCPP_OK) {
        // A failed run may leave the session unusable; the next sentence loads afresh.
        loaded.reset();
        return fail_runtime("engine");
    }

    const float * samples     = nullptr;
    size_t        frames      = 0;
    int           sample_rate = 0;
    int           channels    = 0;
    if (audiocpp_result_audio(handles.result, &samples, &frames, &sample_rate, &channels) != AUDIOCPP_OK || !frames || channels < 1) {
        return fail("noSpeech");
    }
    if (!write_audio(fs::u8path(output), samples, frames, channels)) {
        return fail("output");
    }
    emit("{\"event\":\"done\",\"rate\":" + std::to_string(sample_rate) + "}");
    return 0;
}

// Hears one take: what was said and, where the aligner knows the language, when each heard word
// starts and ends, in milliseconds. The audio is raw mono float32 at `rate`. Qwen3 ASR hears; the
// Qwen3 forced aligner times the words it heard.
static int listen_one(yyjson_val * root, std::optional<Speaker> & loaded) {
    const auto text = [root](const char * key) {
        const char * value = yyjson_get_str(yyjson_obj_get(root, key));
        return std::string(value ? value : "");
    };
    const std::string family   = text("family");
    const std::string file     = text("file");
    const std::string aligner  = text("aligner");
    const std::string audio    = text("audio");
    const std::string language = text("language");
    const fs::path    models   = fs::u8path(text("models"));
    const int64_t     rate     = yyjson_get_int(yyjson_obj_get(root, "rate"));
    const bool        timed    = yyjson_get_bool(yyjson_obj_get(root, "timed"));
    if (family != FAMILY_QWEN3_ASR || file.empty() || aligner.empty() || audio.empty() || rate <= 0) {
        return fail("request");
    }
    std::error_code error;
    fs::current_path(models, error);
    if (error || !fs::exists(fs::u8path(file), error) || !fs::exists(fs::u8path(aligner), error)) {
        return fail("model");
    }
    const std::vector<float> samples = read_floats(fs::u8path(audio));
    if (samples.empty()) {
        return fail("request");
    }
    const int64_t     asked   = yyjson_get_int(yyjson_obj_get(root, "threads"));
    const int         threads = asked > 0 ? (int) asked : (int) std::max(1u, std::thread::hardware_concurrency() / 4);
    const std::string key     = family + "|" + file + "|" + aligner + "|" + std::to_string(threads);
    if (!loaded || loaded->key != key) {
        loaded.reset();
        loaded.emplace();
        loaded->key       = key;
        Handles & handles = loaded->handles;
        if (audiocpp_registry_create(nullptr, &handles.registry) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("engine");
        }
        audiocpp_model_config config = { family.c_str(), nullptr, nullptr, nullptr };
        if (audiocpp_model_load(handles.registry, file.c_str(), &config, nullptr, &handles.model) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("model");
        }
        // Always on the processor, at low priority, so it never competes with rendering.
        audiocpp_backend_config backend = { "cpu", 0, threads };
        handles.options                 = audiocpp_options_create();
        audiocpp_options_set(handles.options, "qwen3_asr.forced_aligner_path", aligner.c_str());
        if (audiocpp_session_create(handles.model, "asr", "offline", &backend, handles.options, &handles.session) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("engine");
        }
    }
    Handles & handles = loaded->handles;
    audiocpp_result_free(handles.result);
    handles.result = nullptr;
    audiocpp_request_free(handles.request);
    handles.request = audiocpp_request_create();
    audiocpp_request_set_audio(handles.request, samples.data(), samples.size(), (int) rate, 1);
    // The voice's language, so short takes are never heard as another one.
    audiocpp_request_set_text(handles.request, "", language.empty() ? nullptr : language.c_str());
    audiocpp_request_set_option(handles.request, "return_timestamps", timed ? "true" : "false");
    // A take is one sentence, so it is heard whole; the words stay inside it, and the text keeps its punctuation.
    audiocpp_request_set_option(handles.request, "audio_chunk_mode", "none");
    audiocpp_request_set_option(handles.request, "clamp_timestamps_to_audio", "true");
    audiocpp_request_set_option(handles.request, "preserve_punctuation", "true");
    if (audiocpp_session_run(handles.session, handles.request, &handles.result) != AUDIOCPP_OK) {
        loaded.reset();
        return fail_runtime("engine");
    }
    const char * heard = nullptr;
    const char * found = nullptr;
    if (audiocpp_result_text(handles.result, &heard, &found) != AUDIOCPP_OK) {
        heard = "";
    }
    // Word times count samples of the audio as it was given.
    const double model_rate = (double) rate;
    std::string  words      = "[";
    const size_t count      = audiocpp_result_word_count(handles.result);
    for (size_t i = 0; i < count; i++) {
        const char * word  = nullptr;
        int64_t      start = 0, end = 0;
        float        confidence = 0;
        if (audiocpp_result_word(handles.result, i, &word, &start, &end, &confidence) != AUDIOCPP_OK) {
            continue;
        }
        if (words.size() > 1) {
            words += ",";
        }
        words += "{\"word\":" + quote(word ? word : "") + ",\"startMs\":" + std::to_string((int64_t) std::llround(start * 1000.0 / model_rate)) +
                 ",\"endMs\":" + std::to_string((int64_t) std::llround(end * 1000.0 / model_rate)) + "}";
    }
    words += "]";
    emit("{\"event\":\"done\",\"heard\":" + quote(heard ? heard : "") + ",\"words\":" + words + "}");
    return 0;
}

// Cleans one recording: noise and room echo out, the voice kept. The audio is raw mono float32 at
// `rate`; the cleaned audio is written the same way, at the model's rate, which `done` reports.
static int clean_one(yyjson_val * root, std::optional<Speaker> & loaded) {
    const auto text = [root](const char * key) {
        const char * value = yyjson_get_str(yyjson_obj_get(root, key));
        return std::string(value ? value : "");
    };
    const std::string family = text("family");
    const std::string file   = text("file");
    const std::string audio  = text("audio");
    const std::string output = text("output");
    const fs::path    models = fs::u8path(text("models"));
    const int64_t     rate   = yyjson_get_int(yyjson_obj_get(root, "rate"));
    if ((family != FAMILY_MOSSFORMER2 && family != FAMILY_VOICE_ISOLATOR) || file.empty() || audio.empty() || output.empty() ||
        rate <= 0) {
        return fail("request");
    }
    std::error_code error;
    fs::current_path(models, error);
    if (error || !fs::exists(fs::u8path(file), error)) {
        return fail("model");
    }
    const std::vector<float> samples = read_floats(fs::u8path(audio));
    if (samples.empty()) {
        return fail("request");
    }
    const int64_t     asked   = yyjson_get_int(yyjson_obj_get(root, "threads"));
    const int         threads = asked > 0 ? (int) asked : (int) std::max(1u, std::thread::hardware_concurrency() / 2);
    const std::string key     = family + "|" + file + "|" + std::to_string(threads);
    if (!loaded || loaded->key != key) {
        loaded.reset();
        loaded.emplace();
        loaded->key       = key;
        Handles & handles = loaded->handles;
        if (audiocpp_registry_create(nullptr, &handles.registry) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("engine");
        }
        audiocpp_model_config config = { family.c_str(), nullptr, nullptr, nullptr };
        if (audiocpp_model_load(handles.registry, file.c_str(), &config, nullptr, &handles.model) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("model");
        }
        // A recording of a few seconds: the processor is quick enough and leaves the card to music.
        audiocpp_backend_config backend = { "cpu", 0, threads };
        handles.options                 = audiocpp_options_create();
        if (audiocpp_session_create(handles.model, "s2s", "offline", &backend, handles.options, &handles.session) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("engine");
        }
    }
    Handles & handles = loaded->handles;
    audiocpp_result_free(handles.result);
    handles.result = nullptr;
    audiocpp_request_free(handles.request);
    handles.request = audiocpp_request_create();
    audiocpp_request_set_audio(handles.request, samples.data(), samples.size(), (int) rate, 1);
    if (audiocpp_session_run(handles.session, handles.request, &handles.result) != AUDIOCPP_OK) {
        loaded.reset();
        return fail_runtime("engine");
    }
    const float * cleaned     = nullptr;
    size_t        frames      = 0;
    int           sample_rate = 0;
    int           channels    = 0;
    if (audiocpp_result_audio(handles.result, &cleaned, &frames, &sample_rate, &channels) != AUDIOCPP_OK || !frames || channels < 1) {
        return fail("noSpeech");
    }
    if (!write_audio(fs::u8path(output), cleaned, frames, channels)) {
        return fail("output");
    }
    emit("{\"event\":\"done\",\"rate\":" + std::to_string(sample_rate) + "}");
    return 0;
}

// A whole conversation in one pass: speaker-labelled turns and one sample recording per speaker.
// Each model reads its own script format, so the engine writes it from the turns.
static int converse_one(yyjson_val * root, std::optional<Speaker> & loaded) {
    const auto text = [root](const char * key) {
        const char * value = yyjson_get_str(yyjson_obj_get(root, key));
        return std::string(value ? value : "");
    };
    const std::string family = text("family");
    const std::string file   = text("file");
    const std::string output = text("output");
    const fs::path    models = fs::u8path(text("models"));
    const bool        vibe   = family == FAMILY_VIBEVOICE;
    const bool        moss   = family == FAMILY_MOSS_TTSD;
    yyjson_val *      turns  = yyjson_obj_get(root, "turns");
    yyjson_val *      voices = yyjson_obj_get(root, "samples");
    const size_t      count  = yyjson_arr_size(voices);
    if ((!vibe && !moss) || file.empty() || output.empty() || !yyjson_is_arr(turns) || !yyjson_arr_size(turns) ||
        !yyjson_is_arr(voices) || count < 1 || count > MAX_SPEAKERS) {
        return fail("request");
    }
    std::error_code error;
    fs::current_path(models, error);
    if (error || !fs::exists(fs::u8path(file), error)) {
        return fail("model");
    }
    std::string samples;
    size_t      index = 0;
    yyjson_val * item = nullptr;
    yyjson_arr_iter iter = yyjson_arr_iter_with(voices);
    while ((item = yyjson_arr_iter_next(&iter))) {
        const char * path = yyjson_get_str(item);
        // The runtime splits the list on commas, so a path holding one cannot be passed.
        if (!path || !*path || std::strchr(path, ',') || !fs::exists(fs::u8path(path), error)) {
            return fail("voice");
        }
        samples += (index++ ? "," : "") + std::string(path);
    }
    std::string script;
    iter = yyjson_arr_iter_with(turns);
    while ((item = yyjson_arr_iter_next(&iter))) {
        const char *  said    = yyjson_get_str(yyjson_obj_get(item, "text"));
        const int64_t speaker = yyjson_get_int(yyjson_obj_get(item, "speaker"));
        if (!said || !*said || speaker < 0 || (size_t) speaker >= count) {
            return fail("request");
        }
        const std::string label = std::to_string(speaker + 1);
        script += vibe ? (script.empty() ? "" : "\n") + std::string("Speaker ") + label + ": " + said
                       : (script.empty() ? "" : " ") + std::string("[S") + label + "] " + said;
    }
    if (!use_cache(models / "cache")) {
        return fail("output");
    }

    Progress progress;
    progress.steps = { { "speech_done", 1.0f } };
    audiocpp_log_set(on_log, &progress);
    Creeper creeper(&progress);

    const int64_t     asked    = yyjson_get_int(yyjson_obj_get(root, "threads"));
    const int         threads  = asked > 0 ? (int) asked : (int) std::max(1u, std::thread::hardware_concurrency() / 2);
    std::string       gpu_name;
    const bool        cpu_only = yyjson_get_bool(yyjson_obj_get(root, "cpuOnly"));
    const int         gpu = cpu_only ? -1 : find_gpu((size_t) yyjson_get_uint(yyjson_obj_get(root, "graphicsMemory")), &gpu_name);
    const std::string key = family + "|" + file + "|" + std::to_string(gpu) + "|" + std::to_string(threads);
    if (!loaded || loaded->key != key) {
        loaded.reset();
        loaded.emplace();
        loaded->key       = key;
        Handles & handles = loaded->handles;
        if (audiocpp_registry_create(nullptr, &handles.registry) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("engine");
        }
        audiocpp_model_config config = { family.c_str(), nullptr, nullptr, nullptr };
        if (audiocpp_model_load(handles.registry, file.c_str(), &config, nullptr, &handles.model) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("model");
        }
        audiocpp_backend_config backend = { gpu >= 0 ? GPU_BACKEND : "cpu", std::max(gpu, 0), threads };
        handles.options                 = audiocpp_options_create();
        if (audiocpp_session_create(handles.model, moss ? "clon" : "tts", "offline", &backend, handles.options,
                                    &handles.session) != AUDIOCPP_OK) {
            loaded.reset();
            return fail_runtime("engine");
        }
    }
    emit("{\"event\":\"device\",\"gpu\":" + (gpu >= 0 ? quote(gpu_name) : std::string("null")) + "}");

    Handles & handles = loaded->handles;
    audiocpp_result_free(handles.result);
    handles.result = nullptr;
    audiocpp_request_free(handles.request);
    handles.request = audiocpp_request_create();
    audiocpp_request_set_text(handles.request, script.c_str(), nullptr);
    yyjson_val *      seed   = yyjson_obj_get(root, "seed");
    const std::string number = std::to_string(yyjson_is_uint(seed) ? yyjson_get_uint(seed) : std::random_device()() & MAX_RANDOM_SEED);
    audiocpp_request_set_option(handles.request, "seed", number.c_str());
    audiocpp_request_set_option(handles.request, "voice_samples", samples.c_str());
    if (moss) {
        // The model reads full language names only, and speaks English and Chinese.
        audiocpp_request_set_option(handles.request, "language", text("language") == "zh" ? "Chinese" : "English");
    }
    if (audiocpp_session_run(handles.session, handles.request, &handles.result) != AUDIOCPP_OK) {
        loaded.reset();
        return fail_runtime("engine");
    }
    const float * audio       = nullptr;
    size_t        frames      = 0;
    int           sample_rate = 0;
    int           channels    = 0;
    if (audiocpp_result_audio(handles.result, &audio, &frames, &sample_rate, &channels) != AUDIOCPP_OK || !frames || channels < 1) {
        return fail("noSpeech");
    }
    if (!write_audio(fs::u8path(output), audio, frames, channels)) {
        return fail("output");
    }
    emit("{\"event\":\"done\",\"rate\":" + std::to_string(sample_rate) + "}");
    return 0;
}

// Speaks one request after another, keeping the model loaded, until the app closes the input.
static int serve_speech(std::string line) {
    // Creating a registry loads the backends, so the first request can find the graphics card.
    audiocpp_registry * backends = nullptr;
    if (audiocpp_registry_create(nullptr, &backends) != AUDIOCPP_OK) {
        return fail_runtime("engine");
    }
    std::optional<Speaker> loaded;
    int                    code = 0;
    do {
        if (line.empty()) {
            continue;
        }
        yyjson_doc * doc  = yyjson_read(line.data(), line.size(), 0);
        yyjson_val * root = yyjson_doc_get_root(doc);
        const char * op   = yyjson_is_obj(root) ? yyjson_get_str(yyjson_obj_get(root, "op")) : nullptr;
        if (op && std::strcmp(op, "listen") == 0) {
            code = listen_one(root, loaded);
        } else if (op && std::strcmp(op, "clean") == 0) {
            code = clean_one(root, loaded);
        } else if (op && std::strcmp(op, "converse") == 0) {
            code = converse_one(root, loaded);
        } else {
            code = yyjson_is_obj(root) ? speak_one(root, loaded) : fail("request");
        }
        yyjson_doc_free(doc);
        audiocpp_log_set(nullptr, nullptr);
    } while (std::getline(std::cin, line));
    loaded.reset();
    audiocpp_registry_free(backends);
    return code;
}

int main() {
#ifdef _WIN32
    // A crash must end the process quietly, without a system dialog.
    // Windows resets a graphics driver that is busy for two seconds, so work is
    // sent in small parts. The Vulkan library reads this when it loads.
    SetEnvironmentVariableA("GGML_VK_MAX_NODES_PER_SUBMIT", "4");
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
    _set_abort_behavior(0, _WRITE_ABORT_MSG | _CALL_REPORTFAULT);
#endif
    std::string line;
    std::getline(std::cin, line);
    yyjson_doc * doc  = yyjson_read(line.data(), line.size(), 0);
    yyjson_val * root = yyjson_doc_get_root(doc);
    const char * op   = yyjson_is_obj(root) ? yyjson_get_str(yyjson_obj_get(root, "op")) : nullptr;
    int          code = 0;
    if (op && (std::strcmp(op, "speak") == 0 || std::strcmp(op, "listen") == 0 || std::strcmp(op, "clean") == 0 ||
               std::strcmp(op, "converse") == 0)) {
        // Speech, conversations, listening and clean-up read further requests from the input and end when the app closes it.
        code = serve_speech(line);
    } else {
        exit_with_app();
        code = yyjson_is_obj(root) ? compose(root) : fail("request");
    }
    // Skips driver teardown, which can hang; the system reclaims everything.
    std::cout.flush();
    std::_Exit(code);
}
