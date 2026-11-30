// Reads one JSON request line on stdin, writes JSON events to stdout, then exits.
// Composes music or speaks; exiting after each job returns all memory to the computer.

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

// Speech in a preset voice, given as the speaker embedding file beside the model.
static int speak(yyjson_val * root) {
    const auto text = [root](const char * key) {
        const char * value = yyjson_get_str(yyjson_obj_get(root, key));
        return std::string(value ? value : "");
    };
    const std::string family = text("family");
    const std::string file   = text("file");
    const std::string script = text("text");
    const std::string voice  = text("voice");
    const std::string output = text("output");
    const fs::path    models = fs::u8path(text("models"));
    if (family != FAMILY_ZONOS3 || file.empty() || script.empty() || voice.empty() || output.empty()) {
        return fail("request");
    }
    if (!use_cache(models / "cache")) {
        return fail("output");
    }

    // The runtime logs nothing per chunk, so the bar creeps until the speech is done.
    Progress progress;
    progress.steps = { { "zonos3.speech_done", 1.0f } };
    audiocpp_log_set(on_log, &progress);
    Creeper creeper(&progress);

    Handles handles;
    if (audiocpp_registry_create(nullptr, &handles.registry) != AUDIOCPP_OK) {
        return fail_runtime("engine");
    }
    std::error_code error;
    fs::current_path(models, error);
    if (error || !fs::exists(fs::u8path(file), error)) {
        return fail("model");
    }
    if (!fs::exists(fs::u8path(voice), error)) {
        return fail("voice");
    }
    emit("{\"event\":\"device\",\"gpu\":null}");

    audiocpp_model_config config = { family.c_str(), nullptr, nullptr, nullptr };
    if (audiocpp_model_load(handles.registry, file.c_str(), &config, nullptr, &handles.model) != AUDIOCPP_OK) {
        return fail_runtime("model");
    }
    const int64_t           asked   = yyjson_get_int(yyjson_obj_get(root, "threads"));
    const int               threads = asked > 0 ? (int) asked : (int) std::max(1u, std::thread::hardware_concurrency() / 2);
    // Speech runs on the processor, which keeps the graphics card free for music.
    audiocpp_backend_config backend = { "cpu", 0, threads };
    handles.options                 = audiocpp_options_create();
    if (audiocpp_session_create(handles.model, "tts", "offline", &backend, handles.options, &handles.session) != AUDIOCPP_OK) {
        return fail_runtime("engine");
    }

    handles.request = audiocpp_request_create();
    audiocpp_request_set_text(handles.request, script.c_str(), nullptr);
    audiocpp_request_set_option(handles.request, "speaker_embedding_file", voice.c_str());
    yyjson_val *      seed   = yyjson_obj_get(root, "seed");
    const std::string number = std::to_string(yyjson_is_uint(seed) ? yyjson_get_uint(seed) : std::random_device()() & MAX_RANDOM_SEED);
    audiocpp_request_set_option(handles.request, "seed", number.c_str());
    // Zero leaves the model's own pace.
    const double rate = yyjson_get_num(yyjson_obj_get(root, "speakingRate"));
    if (rate > 0) {
        const std::string bytes = std::to_string(rate);
        audiocpp_request_set_option(handles.request, "speaking_rate_bps", bytes.c_str());
    }
    if (audiocpp_session_run(handles.session, handles.request, &handles.result) != AUDIOCPP_OK) {
        return fail_runtime("engine");
    }

    const float * samples  = nullptr;
    size_t        frames   = 0;
    int           sample_rate = 0;
    int           channels = 0;
    if (audiocpp_result_audio(handles.result, &samples, &frames, &sample_rate, &channels) != AUDIOCPP_OK || !frames || channels < 1) {
        return fail("noSpeech");
    }
    if (!write_audio(fs::u8path(output), samples, frames, channels)) {
        return fail("output");
    }
    emit("{\"event\":\"done\",\"rate\":" + std::to_string(sample_rate) + "}");
    return 0;
}

static int run(yyjson_val * root) {
    const char * op = yyjson_get_str(yyjson_obj_get(root, "op"));
    if (op && std::strcmp(op, "speak") == 0) {
        return speak(root);
    }
    return compose(root);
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
    exit_with_app();
    yyjson_doc * doc  = yyjson_read(line.data(), line.size(), 0);
    yyjson_val * root = yyjson_doc_get_root(doc);
    const int    code = yyjson_is_obj(root) ? run(root) : fail("request");
    // Skips driver teardown, which can hang; the system reclaims everything.
    std::cout.flush();
    std::_Exit(code);
}
