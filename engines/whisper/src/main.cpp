// Reads JSON request lines on stdin and writes JSON events to stdout.
// The model stays loaded between requests; the process ends when the app closes the input.
//
// Speech is found first and cut at pauses into pieces of up to 30 seconds, the length Whisper
// hears at once. Silence is never transcribed, so nothing is invented in it, times never drift
// on long recordings, and only a few minutes of audio are in memory.

#include "ggml-backend.h"
#include "whisper.h"
#include "yyjson.h"

#include <algorithm>
#include <cmath>
#include <condition_variable>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <filesystem>
#include <fstream>
#include <iostream>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

#ifdef _WIN32
#  include <windows.h>
#endif

namespace fs = std::filesystem;

static const int     RATE              = WHISPER_SAMPLE_RATE;
static const int64_t HEADER_BYTES      = 44;
// Speech is looked for in steps this long.
static const int64_t STEP              = 60 * (int64_t) RATE;
// Samples behind each speech probability.
static const int64_t WINDOW            = 512;
static const float   SPEECH            = 0.35f;
static const int64_t LONGEST_PIECE     = 29 * (int64_t) RATE;
// Whisper writes up to 224 tokens at once, which some scripts fill in half the time.
static const int64_t LONGEST_DENSE     = 15 * (int64_t) RATE;
// A longer pause starts a new piece, so Whisper never fills it with words.
static const int64_t LONGEST_PAUSE     = 3 * (int64_t) RATE;
// Shorter pauses belong to the speech around them.
static const int64_t SHORTEST_PAUSE    = RATE * 3 / 10;
static const int64_t SHORTEST_SPEECH   = RATE / 10;
static const int64_t SPEECH_PAD        = RATE / 5;
// Loudness is evened out from levels measured this often, towards a level speech usually has.
static const int64_t LEVEL_STEP        = RATE / 10;
static const int64_t LEVEL_REACH       = 5;
static const float   SPEECH_LEVEL      = 0.07f;
static const float   MAX_GAIN          = 32.0f;
static const int64_t SHORTEST_WORD_MS  = 60;
static const int64_t LONGEST_TAIL_MS   = 500;
// The model notices a word this long before it is over.
static const int64_t WORD_LEAD_MS      = 80;
static const size_t  MIN_GPU_MEMORY    = 1024ull * 1024 * 1024;
static const int     DEFAULT_BEAM      = 5;
static const size_t  DETECT_PIECES     = 5;

static void emit(const std::string & json) {
    std::cout << json << "\n";
    std::cout.flush();
}

static bool fail(const char * code) {
    emit(std::string("{\"event\":\"error\",\"code\":\"") + code + "\"}");
    return false;
}

static std::string quote(const std::string & text) {
    yyjson_mut_doc * doc = yyjson_mut_doc_new(nullptr);
    yyjson_mut_doc_set_root(doc, yyjson_mut_strn(doc, text.data(), text.size()));
    char *      json = yyjson_mut_write(doc, YYJSON_WRITE_ALLOW_INVALID_UNICODE, nullptr);
    std::string out  = json ? json : "\"\"";
    free(json);
    yyjson_mut_doc_free(doc);
    return out;
}

// Requests, read on their own thread. When the app closes the input it is gone, so the engine
// stops at once instead of holding memory or the graphics card.
class Requests {
  public:
    void start() {
        std::thread([this] {
            std::string line;
            while (std::getline(std::cin, line)) {
                std::lock_guard<std::mutex> lock(mutex);
                lines.push_back(std::move(line));
                ready.notify_one();
            }
            std::_Exit(0);
        }).detach();
    }

    std::string next() {
        std::unique_lock<std::mutex> lock(mutex);
        ready.wait(lock, [this] { return !lines.empty(); });
        std::string line = std::move(lines.front());
        lines.pop_front();
        return line;
    }

  private:
    std::mutex              mutex;
    std::condition_variable ready;
    std::deque<std::string> lines;
};

// 16 kHz mono 16-bit WAV with a plain 44-byte header, as the app writes it.
class Audio {
  public:
    bool open(const fs::path & path) {
        file.open(path, std::ios::binary);
        char header[HEADER_BYTES];
        if (!file.read(header, HEADER_BYTES) || std::memcmp(header, "RIFF", 4) != 0 || std::memcmp(header + 36, "data", 4) != 0) {
            return false;
        }
        uint32_t rate = 0;
        uint16_t format[2], bits = 0;
        std::memcpy(format, header + 20, 4);
        std::memcpy(&rate, header + 24, 4);
        std::memcpy(&bits, header + 34, 2);
        if (format[0] != 1 || format[1] != 1 || rate != (uint32_t) RATE || bits != 16) {
            return false;
        }
        file.seekg(0, std::ios::end);
        samples = ((int64_t) file.tellg() - HEADER_BYTES) / 2;
        return samples >= 0;
    }

    int64_t total() const { return samples; }

    // Learns how loud each moment is, so a distant speaker is heard as well as a near one.
    void measure() {
        std::vector<float> levels;
        for (int64_t start = 0; start < samples; start += STEP) {
            const std::vector<float> data = read(start, STEP);
            for (size_t i = 0; i < data.size(); i += LEVEL_STEP) {
                const size_t end   = std::min(data.size(), i + (size_t) LEVEL_STEP);
                double       power = 0.0;
                for (size_t k = i; k < end; k++) {
                    power += (double) data[k] * data[k];
                }
                levels.push_back((float) std::sqrt(power / (double) (end - i)));
            }
        }
        std::vector<float> found(levels.size());
        for (int64_t i = 0; i < (int64_t) levels.size(); i++) {
            const auto from = levels.begin() + std::max<int64_t>(0, i - LEVEL_REACH);
            const auto to   = levels.begin() + std::min<int64_t>((int64_t) levels.size(), i + LEVEL_REACH + 1);
            found[i]        = std::clamp(SPEECH_LEVEL / std::max(*std::max_element(from, to), 1e-6f), 1.0f, MAX_GAIN);
        }
        gains = std::move(found);
    }

    std::vector<float> read(int64_t from, int64_t count) {
        count = std::max<int64_t>(0, std::min(count, samples - from));
        std::vector<int16_t> data((size_t) count);
        file.clear();
        file.seekg(HEADER_BYTES + from * 2);
        file.read(reinterpret_cast<char *>(data.data()), (std::streamsize) (count * 2));
        std::vector<float> out((size_t) count);
        for (int64_t i = 0; i < count; i++) {
            out[i] = std::clamp((float) data[i] / 32768.0f * gain(from + i), -1.0f, 1.0f);
        }
        return out;
    }

  private:
    // Levels belong to the middle of their step; in between the gain moves evenly.
    float gain(int64_t sample) const {
        if (gains.empty()) {
            return 1.0f;
        }
        const float   place = std::max(0.0f, (float) ((double) sample / (double) LEVEL_STEP - 0.5));
        const int64_t index = std::min<int64_t>((int64_t) place, (int64_t) gains.size() - 1);
        const int64_t next  = std::min<int64_t>(index + 1, (int64_t) gains.size() - 1);
        return gains[index] + (gains[next] - gains[index]) * std::min(1.0f, place - (float) index);
    }

    std::ifstream      file;
    int64_t            samples = 0;
    std::vector<float> gains;
};

struct Gpu {
    int         index = -1;
    std::string name;
};

// The largest dedicated card that can hold the model. `index` counts cards as Whisper does.
static Gpu find_gpu(size_t needed) {
    Gpu    best;
    size_t best_memory = std::max(needed, MIN_GPU_MEMORY);
    int    index       = 0;
    for (size_t i = 0; i < ggml_backend_dev_count(); i++) {
        ggml_backend_dev_t dev  = ggml_backend_dev_get(i);
        const auto         type = ggml_backend_dev_type(dev);
        if (type != GGML_BACKEND_DEVICE_TYPE_GPU && type != GGML_BACKEND_DEVICE_TYPE_IGPU) {
            continue;
        }
        size_t free_memory = 0, total = 0;
        ggml_backend_dev_memory(dev, &free_memory, &total);
        if (type == GGML_BACKEND_DEVICE_TYPE_GPU && total >= best_memory) {
            best        = { index, ggml_backend_dev_description(dev) };
            best_memory = total;
        }
        index++;
    }
    return best;
}

struct Freer {
    void operator()(whisper_context * context) const { whisper_free(context); }
    void operator()(whisper_vad_context * context) const { whisper_vad_free(context); }
    void operator()(whisper_vad_segments * segments) const { whisper_vad_free_segments(segments); }
};

struct Loaded {
    std::string                                 key;
    std::unique_ptr<whisper_context, Freer>     model;
    std::unique_ptr<whisper_vad_context, Freer> vad;
};

// A stretch of the recording, in samples.
struct Piece {
    int64_t from;
    int64_t to;
};

// How likely each window of the recording is speech.
static bool listen(whisper_vad_context * vad, Audio & audio, std::vector<float> & speech) {
    whisper_vad_reset_state(vad);
    for (int64_t start = 0; start < audio.total(); start += STEP) {
        const std::vector<float> samples = audio.read(start, STEP);
        if (!whisper_vad_detect_speech_no_reset(vad, samples.data(), (int) samples.size())) {
            return false;
        }
        const float * found = whisper_vad_probs(vad);
        speech.insert(speech.end(), found, found + whisper_vad_n_probs(vad));
    }
    return true;
}

// The least speech-like moment to cut at, in the second half of a stretch.
static int64_t quietest(const std::vector<float> & speech, int64_t from, int64_t to) {
    int64_t best  = to / WINDOW;
    float   least = 1e9f;
    for (int64_t i = (from + to) / 2 / WINDOW; i + 2 < to / WINDOW; i++) {
        const float sum = speech[i] + speech[i + 1] + speech[i + 2];
        if (sum <= least) {
            least = sum;
            best  = i + 1;
        }
    }
    return best * WINDOW + WINDOW / 2;
}

// Groups speech into pieces for Whisper.
static std::vector<Piece> find_pieces(const std::vector<float> & speech, int64_t total, int64_t longest) {
    std::vector<Piece> parts;
    for (int64_t i = 0; i < (int64_t) speech.size(); i++) {
        if (speech[i] < SPEECH) {
            continue;
        }
        const int64_t from = i * WINDOW, to = std::min(total, (i + 1) * WINDOW);
        if (!parts.empty() && from - parts.back().to < SHORTEST_PAUSE) {
            parts.back().to = to;
        } else {
            parts.push_back({ from, to });
        }
    }
    std::vector<Piece> pieces;
    for (const Piece & part : parts) {
        if (part.to - part.from < SHORTEST_SPEECH) {
            continue;
        }
        // The padding never reaches into the piece before.
        int64_t       from = std::max(part.from - SPEECH_PAD, pieces.empty() ? 0 : pieces.back().to);
        const int64_t to   = std::min(part.to + SPEECH_PAD, total);
        if (!pieces.empty() && to - pieces.back().from <= longest && from - pieces.back().to <= LONGEST_PAUSE) {
            pieces.back().to = to;
            continue;
        }
        while (to - from > longest) {
            const int64_t cut = quietest(speech, from, from + longest);
            pieces.push_back({ from, cut });
            from = cut;
        }
        pieces.push_back({ from, to });
    }
    return pieces;
}

struct Word {
    std::string text;
    int64_t     start_ms;
    int64_t     end_ms;
    bool        join;
};

// Complete UTF-8, since one character may be spread over several tokens.
static bool is_complete(const std::string & text) {
    size_t i = 0;
    while (i < text.size()) {
        const auto   byte   = (unsigned char) text[i];
        const size_t length = byte < 0x80 ? 1 : byte >= 0xf0 ? 4 : byte >= 0xe0 ? 3 : 2;
        if (i + length > text.size()) {
            return false;
        }
        i += length;
    }
    return true;
}

static bool is_punctuation(const std::string & text) {
    static const std::vector<std::string> marks = { "，", "。", "！", "？", "、", "；", "：", "」", "』", "）", "”", "’", "…", "।", "॥", "؟", "،", "؛" };
    return std::all_of(text.begin(), text.end(), [](char c) { return std::ispunct((unsigned char) c) != 0; }) ||
           std::any_of(marks.begin(), marks.end(), [&](const std::string & mark) { return text == mark; });
}

// Languages written without spaces: each token is its own unit.
static bool is_unspaced(const std::string & language) {
    static const std::vector<std::string> codes = { "zh", "ja", "yue", "th", "lo", "my", "km" };
    return std::find(codes.begin(), codes.end(), language) != codes.end();
}

// The model tells when each word has been said. A word starts where the one before ended, or
// where the voice comes back after a pause.
static void place(std::vector<Word> & words, const std::vector<float> & speech, int64_t start_ms, int64_t end_ms) {
    const auto window = [&](int64_t ms) { return std::clamp<int64_t>(ms * RATE / 1000 / WINDOW, 0, (int64_t) speech.size() - 1); };
    const auto moment = [](int64_t index) { return index * WINDOW * 1000 / RATE; };
    int64_t    last   = start_ms;
    for (Word & word : words) {
        word.end_ms   = std::max(word.end_ms, last + SHORTEST_WORD_MS);
        word.start_ms = last;
        int quiet     = 0;
        // Backwards from the end of the word to the nearest pause.
        for (int64_t i = window(word.end_ms - SHORTEST_WORD_MS); i >= window(last); i--) {
            quiet = speech[i] < SPEECH ? quiet + 1 : 0;
            if (quiet == 3) {
                word.start_ms = std::clamp(moment(i + 3), last, word.end_ms - SHORTEST_WORD_MS);
                break;
            }
        }
        last = word.end_ms;
    }
    // The last word before a pause lasts until the voice stops.
    for (size_t i = 0; i < words.size(); i++) {
        const int64_t limit = std::min(words[i].end_ms + LONGEST_TAIL_MS, i + 1 < words.size() ? words[i + 1].start_ms : end_ms);
        int64_t       at    = window(words[i].end_ms);
        while (moment(at + 1) <= limit && speech[at] >= SPEECH) {
            at++;
        }
        words[i].end_ms = std::clamp(moment(at), words[i].end_ms, std::max(limit, words[i].end_ms));
    }
}

// Scripts that take several tokens for one letter.
static bool is_dense(const std::string & language) {
    static const std::vector<std::string> codes = { "hi", "mr", "ne", "sa", "bn", "as", "pa", "gu", "ta", "te", "kn", "ml", "si", "th", "lo", "my", "km", "bo", "ka", "hy", "am" };
    return std::find(codes.begin(), codes.end(), language) != codes.end();
}

static std::vector<Word> collect(whisper_context * model, const std::string & language, const std::vector<float> & speech, int64_t offset_ms, int64_t length_ms) {
    const bool        unspaced = is_unspaced(language);
    std::vector<Word> words;
    for (int s = 0; s < whisper_full_n_segments(model); s++) {
        std::string partial;
        for (int t = 0; t < whisper_full_n_tokens(model, s); t++) {
            const whisper_token_data data = whisper_full_get_token_data(model, s, t);
            if (data.id >= whisper_token_eot(model)) {
                continue;
            }
            partial += whisper_full_get_token_text(model, s, t);
            if (!is_complete(partial)) {
                continue;
            }
            std::string token = std::move(partial);
            partial.clear();
            const bool   spaced = token.front() == ' ';
            const size_t from   = token.find_first_not_of(' ');
            if (from == std::string::npos) {
                continue;
            }
            token.erase(0, from);
            const int64_t end   = offset_ms + std::clamp<int64_t>(data.t_dtw >= 0 ? data.t_dtw * 10 + WORD_LEAD_MS : data.t1 * 10, 0, length_ms);
            const bool    mark  = is_punctuation(token);
            const bool    fresh = words.empty() || (spaced && !(mark && token.size() == 1 && token != "-")) || (!mark && (unspaced || t == 0));
            if (fresh) {
                words.push_back({ token, end, end, unspaced && !spaced && !words.empty() });
            } else {
                words.back().text += token;
                // A mark is written after the word was said.
                words.back().end_ms = mark ? words.back().end_ms : end;
            }
        }
    }
    place(words, speech, offset_ms, offset_ms + length_ms);
    return words;
}

static void emit_words(const std::vector<Word> & words) {
    std::string json = "{\"event\":\"words\",\"words\":[";
    for (size_t i = 0; i < words.size(); i++) {
        const Word & word = words[i];
        json += std::string(i ? "," : "") + "{\"text\":" + quote(word.text) + ",\"startMs\":" + std::to_string(word.start_ms) +
                ",\"endMs\":" + std::to_string(word.end_ms) + (word.join ? ",\"join\":true}" : "}");
    }
    emit(json + "]}");
}

// Which parts of a model follow the speech word by word, told from the model file's header.
static whisper_alignment_heads_preset alignment_heads(const fs::path & model) {
    enum { MAGIC, VOCABULARY, AUDIO_CONTEXT, AUDIO_STATE, AUDIO_HEADS, AUDIO_LAYERS, TEXT_CONTEXT, TEXT_STATE, TEXT_HEADS, TEXT_LAYERS, MELS, FIELDS };
    int32_t       header[FIELDS] = {};
    std::ifstream file(model, std::ios::binary);
    file.read(reinterpret_cast<char *>(header), sizeof(header));
    const bool english = header[VOCABULARY] == 51864;
    switch (header[TEXT_LAYERS]) {
        case 4:
            return header[AUDIO_LAYERS] == 32 ? WHISPER_AHEADS_LARGE_V3_TURBO : english ? WHISPER_AHEADS_TINY_EN : WHISPER_AHEADS_TINY;
        case 6:
            return english ? WHISPER_AHEADS_BASE_EN : WHISPER_AHEADS_BASE;
        case 12:
            return english ? WHISPER_AHEADS_SMALL_EN : WHISPER_AHEADS_SMALL;
        case 24:
            return english ? WHISPER_AHEADS_MEDIUM_EN : WHISPER_AHEADS_MEDIUM;
        case 32:
            return header[MELS] == 128 ? WHISPER_AHEADS_LARGE_V3 : WHISPER_AHEADS_LARGE_V2;
        default:
            return WHISPER_AHEADS_NONE;
    }
}

static bool load(Loaded & loaded, const fs::path & model, const fs::path & vad, const Gpu & gpu, int threads) {
    const std::string key = model.u8string() + "|" + gpu.name + "|" + std::to_string(threads);
    if (loaded.model && loaded.key == key) {
        return true;
    }
    loaded = {};
    whisper_context_params params = whisper_context_default_params();
    params.use_gpu                = gpu.index >= 0;
    params.gpu_device             = std::max(0, gpu.index);
    params.dtw_aheads_preset      = alignment_heads(model);
    params.dtw_token_timestamps   = params.dtw_aheads_preset != WHISPER_AHEADS_NONE;
    // Times come from the attention itself, which the quick kind does not keep.
    params.flash_attn             = !params.dtw_token_timestamps;
    loaded.model.reset(whisper_init_from_file_with_params(model.u8string().c_str(), params));
    whisper_vad_context_params vad_params = whisper_vad_default_context_params();
    // So small that a single processor thread is the quickest place for it.
    vad_params.n_threads = 1;
    vad_params.use_gpu   = false;
    loaded.vad.reset(whisper_vad_init_from_file_with_params(vad.u8string().c_str(), vad_params));
    loaded.key = key;
    return loaded.model && loaded.vad;
}

static std::vector<float> read_piece(Audio & audio, const Piece & piece) {
    std::vector<float> samples = audio.read(piece.from, piece.to - piece.from);
    // Whisper skips anything shorter than a second.
    samples.resize(std::max(samples.size(), (size_t) (RATE * 11 / 10)), 0.0f);
    return samples;
}

// One language for the whole recording, heard in the longest of the first pieces. A short or
// unclear sentence never changes it.
static bool detect(whisper_context * model, Audio & audio, const std::vector<Piece> & pieces, int threads, std::string & language) {
    const auto               end     = pieces.begin() + std::min<size_t>(pieces.size(), DETECT_PIECES);
    const auto               longest = std::max_element(pieces.begin(), end, [](const Piece & a, const Piece & b) { return a.to - a.from < b.to - b.from; });
    const std::vector<float> samples = read_piece(audio, *longest);
    std::vector<float>       chances((size_t) whisper_lang_max_id() + 1);
    if (whisper_pcm_to_mel(model, samples.data(), (int) samples.size(), threads) != 0) {
        return false;
    }
    const int found = whisper_lang_auto_detect(model, 0, threads, chances.data());
    if (found < 0) {
        return false;
    }
    language = whisper_lang_str(found);
    emit("{\"event\":\"language\",\"language\":" + quote(language) + ",\"probability\":" + std::to_string(chances[found]) + "}");
    return true;
}

static bool transcribe(yyjson_val * root, Loaded & loaded) {
    const auto text = [root](const char * key) {
        const char * value = yyjson_get_str(yyjson_obj_get(root, key));
        return std::string(value ? value : "");
    };
    const fs::path model = fs::u8path(text("model")), vad = fs::u8path(text("vad"));
    std::string    language = text("language");
    if (!language.empty() && whisper_lang_id(language.c_str()) < 0) {
        return fail("request");
    }
    Audio audio;
    if (!audio.open(fs::u8path(text("audio")))) {
        return fail("audio");
    }
    std::error_code error;
    if (!fs::exists(model, error) || !fs::exists(vad, error)) {
        return fail("model");
    }
    const int asked   = (int) yyjson_get_int(yyjson_obj_get(root, "threads"));
    const int threads = asked > 0 ? asked : (int) std::max(1u, std::thread::hardware_concurrency() / 2);
    const Gpu gpu     = yyjson_get_bool(yyjson_obj_get(root, "cpuOnly")) ? Gpu{} : find_gpu((size_t) yyjson_get_uint(yyjson_obj_get(root, "graphicsMemory")));
    emit("{\"event\":\"device\",\"gpu\":" + (gpu.index >= 0 ? quote(gpu.name) : std::string("null")) + "}");
    if (!load(loaded, model, vad, gpu, threads)) {
        loaded = {};
        return fail("model");
    }

    std::vector<float> speech;
    audio.measure();
    if (!listen(loaded.vad.get(), audio, speech)) {
        return fail("engine");
    }
    std::vector<Piece> pieces = find_pieces(speech, audio.total(), LONGEST_PIECE);
    if (pieces.empty()) {
        return fail("noSpeech");
    }

    // Names and rare words, as a line Whisper reads before each piece.
    std::string  vocabulary;
    yyjson_val * terms = yyjson_obj_get(root, "vocabulary");
    for (size_t i = 0; i < yyjson_arr_size(terms); i++) {
        const char * term = yyjson_get_str(yyjson_arr_get(terms, i));
        vocabulary += term && *term ? (vocabulary.empty() ? "" : ", ") + std::string(term) : "";
    }
    const int           beam   = (int) yyjson_get_int(yyjson_obj_get(root, "beam"));
    const int           width  = beam > 0 ? beam : DEFAULT_BEAM;
    whisper_full_params params = whisper_full_default_params(width > 1 ? WHISPER_SAMPLING_BEAM_SEARCH : WHISPER_SAMPLING_GREEDY);
    params.beam_search.beam_size = width;
    params.n_threads             = threads;
    params.print_progress        = false;
    params.print_realtime        = false;
    params.print_timestamps      = false;
    params.print_special         = false;
    params.token_timestamps      = true;
    params.no_context            = true;
    // Keeps out note signs and sound labels such as [MUSIC].
    params.suppress_nst          = true;
    params.initial_prompt        = vocabulary.empty() ? nullptr : vocabulary.c_str();

    if (language.empty() && !detect(loaded.model.get(), audio, pieces, threads, language)) {
        return fail("engine");
    }
    params.language = language.c_str();
    if (is_dense(language)) {
        pieces = find_pieces(speech, audio.total(), LONGEST_DENSE);
    }

    int64_t total = 0, done = 0;
    for (const Piece & piece : pieces) {
        total += piece.to - piece.from;
    }
    bool any = false;
    for (const Piece & piece : pieces) {
        const std::vector<float> samples = read_piece(audio, piece);
        if (whisper_full(loaded.model.get(), params, samples.data(), (int) samples.size()) != 0) {
            loaded = {};
            return fail("engine");
        }
        const std::vector<Word> words = collect(loaded.model.get(), language, speech, piece.from * 1000 / RATE, (piece.to - piece.from) * 1000 / RATE);
        any                           = any || !words.empty();
        emit_words(words);
        done += piece.to - piece.from;
        emit("{\"event\":\"progress\",\"value\":" + std::to_string((double) done / (double) total) + "}");
    }
    if (!any) {
        return fail("noSpeech");
    }
    emit("{\"event\":\"done\"}");
    return true;
}

int main() {
#ifdef _WIN32
    // Windows resets a graphics driver that is busy for two seconds, so work is sent in small
    // parts. The Vulkan library reads this when it loads.
    SetEnvironmentVariableA("GGML_VK_MAX_NODES_PER_SUBMIT", "16");
    // A crash must end the process quietly, without a system dialog.
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX);
    _set_abort_behavior(0, _WRITE_ABORT_MSG | _CALL_REPORTFAULT);
#endif
    const auto quiet = [](ggml_log_level, const char *, void *) {};
    whisper_log_set(quiet, nullptr);
    ggml_log_set(quiet, nullptr);
    ggml_backend_load_all();

    Requests requests;
    requests.start();
    Loaded loaded;
    while (true) {
        const std::string line = requests.next();
        yyjson_doc *      doc  = yyjson_read(line.data(), line.size(), 0);
        yyjson_val *      root = yyjson_doc_get_root(doc);
        const char *      op   = yyjson_is_obj(root) ? yyjson_get_str(yyjson_obj_get(root, "op")) : nullptr;
        if (op && std::strcmp(op, "transcribe") == 0) {
            transcribe(root, loaded);
        } else {
            fail("request");
        }
        yyjson_doc_free(doc);
    }
}
