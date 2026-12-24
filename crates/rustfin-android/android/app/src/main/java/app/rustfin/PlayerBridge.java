package app.rustfin;

import android.app.Activity;
import android.content.Intent;
import androidx.core.content.FileProvider;
import java.io.File;
import android.content.pm.ActivityInfo;
import android.graphics.PixelFormat;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.widget.FrameLayout;

import androidx.media3.common.C;
import androidx.media3.common.Format;
import androidx.media3.common.MediaItem;
import androidx.media3.common.PlaybackException;
import androidx.media3.common.Player;
import androidx.media3.common.TrackSelectionOverride;
import androidx.media3.common.TrackSelectionParameters;
import androidx.media3.common.Tracks;
import androidx.media3.common.text.Cue;
import androidx.media3.common.text.CueGroup;
import androidx.media3.exoplayer.ExoPlayer;

import java.util.ArrayList;
import java.util.Collections;
import java.util.List;

/**
 * Cola Java do player Media3. So primitivas de reproducao para o Rust
 * chamar via JNI: nenhuma tela, nenhuma regra de negocio.
 *
 * O ExoPlayer vive na thread principal; todo comando e postado nela e
 * toda leitura devolve copia em cache atualizada nela, entao o Rust pode
 * chamar de qualquer thread. Nada aqui lanca excecao para fora.
 */
public final class PlayerBridge {

    private PlayerBridge() {
    }

    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static final String EMPTY_TRACKS = "{\"audio\":[],\"subtitle\":[]}";

    private static volatile Activity activity;
    private static volatile boolean fullscreen;

    // So tocados na thread principal.
    private static ExoPlayer player;
    private static SurfaceView surfaceView;
    private static int formatoAnterior = PixelFormat.OPAQUE;
    private static boolean formatoGuardado;
    private static List<Tracks.Group> gruposAudio = Collections.emptyList();
    private static List<Tracks.Group> gruposLegenda = Collections.emptyList();

    // Cache lido pelo Rust de qualquer thread.
    private static volatile long cachePosicaoMs;
    private static volatile long cacheDuracaoMs = -1;
    private static volatile long cacheBufferMs;
    private static volatile boolean cacheTocando;
    private static volatile String cacheErro = "";
    private static volatile String cacheCue = "";
    private static volatile String cacheTracks = EMPTY_TRACKS;

    private static final Runnable ATUALIZAR_CACHE = new Runnable() {
        @Override
        public void run() {
            try {
                if (player != null) {
                    atualizarCache();
                    MAIN.postDelayed(this, 250);
                }
            } catch (Throwable ignorado) {
            }
        }
    };

    private static final Player.Listener LISTENER = new Player.Listener() {
        @Override
        public void onPlayerError(PlaybackException error) {
            try {
                String msg = error.getMessage();
                cacheErro = (msg == null || msg.isEmpty())
                        ? ("erro de reproducao " + error.errorCode)
                        : msg;
                cacheTocando = false;
            } catch (Throwable ignorado) {
            }
        }

        @Override
        public void onCues(CueGroup cueGroup) {
            try {
                StringBuilder sb = new StringBuilder();
                for (Cue cue : cueGroup.cues) {
                    if (cue.text != null && cue.text.length() > 0) {
                        if (sb.length() > 0) {
                            sb.append('\n');
                        }
                        sb.append(cue.text);
                    }
                }
                cacheCue = sb.toString();
            } catch (Throwable ignorado) {
            }
        }

        @Override
        public void onTracksChanged(Tracks tracks) {
            try {
                reconstruirTracks(tracks);
            } catch (Throwable ignorado) {
            }
        }

        @Override
        public void onIsPlayingChanged(boolean isPlaying) {
            cacheTocando = isPlaying;
        }

        @Override
        public void onPlaybackStateChanged(int playbackState) {
            try {
                atualizarCache();
            } catch (Throwable ignorado) {
            }
        }
    };

    // ------------------------------------------------------------------
    // API chamada pelo Rust via JNI
    // ------------------------------------------------------------------

    public static void init(Activity act) {
        try {
            activity = act;
        } catch (Throwable ignorado) {
        }
    }

    public static void play(final String url, final String subtitleUrl,
                            final String subtitleMime, final long startMs) {
        try {
            cacheErro = "";
            cacheCue = "";
            MAIN.post(new Runnable() {
                @Override
                public void run() {
                    try {
                        tocar(url, subtitleUrl, subtitleMime, startMs);
                    } catch (Throwable t) {
                        cacheErro = mensagem(t);
                        cacheTocando = false;
                    }
                }
            });
        } catch (Throwable t) {
            cacheErro = mensagem(t);
        }
    }

    public static void pause() {
        cacheTocando = false;
        postar(new Runnable() {
            @Override
            public void run() {
                if (player != null) {
                    player.pause();
                    atualizarCache();
                }
            }
        });
    }

    public static void resume() {
        postar(new Runnable() {
            @Override
            public void run() {
                if (player != null) {
                    player.play();
                    atualizarCache();
                }
            }
        });
    }

    public static void stop() {
        cacheTocando = false;
        cachePosicaoMs = 0;
        cacheDuracaoMs = -1;
        cacheBufferMs = 0;
        cacheCue = "";
        cacheTracks = EMPTY_TRACKS;
        postar(new Runnable() {
            @Override
            public void run() {
                parar();
            }
        });
    }

    public static void seekTo(final long ms) {
        postar(new Runnable() {
            @Override
            public void run() {
                if (player != null) {
                    player.seekTo(Math.max(0, ms));
                    atualizarCache();
                }
            }
        });
    }

    public static void setSpeed(final float speed) {
        postar(new Runnable() {
            @Override
            public void run() {
                if (player != null && speed > 0) {
                    player.setPlaybackSpeed(speed);
                }
            }
        });
    }

    public static long positionMs() {
        return Math.max(0, cachePosicaoMs);
    }

    /** Duracao total, ou -1 enquanto desconhecida. */
    public static long durationMs() {
        return cacheDuracaoMs;
    }

    public static long bufferedMs() {
        return Math.max(0, cacheBufferMs);
    }

    public static boolean isPlaying() {
        return cacheTocando;
    }

    /** Ultimo erro de reproducao, ou texto vazio se nao houve. */
    public static String error() {
        String e = cacheErro;
        return e == null ? "" : e;
    }

    /** Texto da legenda no instante atual, ou texto vazio. */
    public static String cueText() {
        String c = cacheCue;
        return c == null ? "" : c;
    }

    /**
     * {"audio":[{"label":"...","language":"por","selected":true}],
     *  "subtitle":[...]}
     * O indice de cada grupo e a posicao dele no array do seu tipo, o
     * mesmo indice que selectAudio e selectSubtitle recebem.
     */
    public static String tracksJson() {
        String t = cacheTracks;
        return t == null ? EMPTY_TRACKS : t;
    }

    public static void selectAudio(final int groupIndex) {
        postar(new Runnable() {
            @Override
            public void run() {
                selecionar(gruposAudio, groupIndex, C.TRACK_TYPE_AUDIO, false);
            }
        });
    }

    /** groupIndex -1 desliga a legenda. */
    public static void selectSubtitle(final int groupIndex) {
        postar(new Runnable() {
            @Override
            public void run() {
                selecionar(gruposLegenda, groupIndex, C.TRACK_TYPE_TEXT, true);
            }
        });
    }

    /** Abre o instalador do sistema para o APK baixado pelo Rust. */
    public static void installApk(final String path) {
        postar(new Runnable() {
            @Override
            public void run() {
                Activity act = activity;
                if (act == null || path == null) {
                    return;
                }
                File apk = new File(path);
                android.net.Uri uri = FileProvider.getUriForFile(
                        act, act.getPackageName() + ".fileprovider", apk);
                Intent intent = new Intent(Intent.ACTION_VIEW);
                intent.setDataAndType(uri, "application/vnd.android.package-archive");
                intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                act.startActivity(intent);
            }
        });
    }


    // Download em segundo plano pelo servico em primeiro plano.
    public static void startDownload(final String url, final String path,
                                     final String title, final String id) {
        postar(new Runnable() {
            @Override
            public void run() {
                Activity act = activity;
                if (act == null) {
                    return;
                }
                if (Build.VERSION.SDK_INT >= 33
                        && act.checkSelfPermission("android.permission.POST_NOTIFICATIONS")
                                != android.content.pm.PackageManager.PERMISSION_GRANTED) {
                    act.requestPermissions(
                            new String[]{"android.permission.POST_NOTIFICATIONS"}, 4201);
                }
                DownloadService.writeSpec(act, id, url, path, title);
                Intent intent = new Intent(act, DownloadService.class);
                intent.setAction(DownloadService.ACTION_START);
                intent.putExtra("id", id);
                act.startForegroundService(intent);
            }
        });
    }

    public static void pauseDownload(final String id) {
        downloadAction(DownloadService.ACTION_PAUSE, id);
    }

    public static void cancelDownload(final String id) {
        downloadAction(DownloadService.ACTION_CANCEL, id);
    }

    private static void downloadAction(final String action, final String id) {
        postar(new Runnable() {
            @Override
            public void run() {
                Activity act = activity;
                if (act == null) {
                    return;
                }
                Intent intent = new Intent(act, DownloadService.class);
                intent.setAction(action);
                intent.putExtra("id", id);
                act.startService(intent);
            }
        });
    }

    public static void setFullscreen(final boolean valor) {
        fullscreen = valor;
        postar(new Runnable() {
            @Override
            public void run() {
                aplicarFullscreen(valor);
            }
        });
    }

    // ------------------------------------------------------------------
    // Internos, sempre na thread principal
    // ------------------------------------------------------------------

    private static void postar(final Runnable comando) {
        try {
            MAIN.post(new Runnable() {
                @Override
                public void run() {
                    try {
                        comando.run();
                    } catch (Throwable t) {
                        cacheErro = mensagem(t);
                    }
                }
            });
        } catch (Throwable ignorado) {
        }
    }

    private static String mensagem(Throwable t) {
        String m = t.getMessage();
        return (m == null || m.isEmpty()) ? t.getClass().getSimpleName() : m;
    }

    private static void tocar(String url, String subtitleUrl,
                              String subtitleMime, long startMs) {
        Activity act = activity;
        if (act == null) {
            cacheErro = "PlayerBridge.init nao foi chamado";
            return;
        }
        if (url == null || url.isEmpty()) {
            cacheErro = "url vazia";
            return;
        }

        garantirSurface(act);

        Window janela = act.getWindow();
        if (!formatoGuardado) {
            formatoAnterior = janela.getAttributes().format;
            formatoGuardado = true;
        }
        janela.setFormat(PixelFormat.TRANSLUCENT);
        janela.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        act.setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE);
        aplicarFullscreen(fullscreen);

        if (player == null) {
            player = new ExoPlayer.Builder(act).build();
            player.addListener(LISTENER);
        }
        player.setVideoSurfaceView(surfaceView);

        MediaItem.Builder item = new MediaItem.Builder().setUri(Uri.parse(url));
        if (subtitleUrl != null && !subtitleUrl.isEmpty()) {
            String mime = (subtitleMime != null && !subtitleMime.isEmpty())
                    ? subtitleMime
                    : mimeDaLegenda(subtitleUrl);
            item.setSubtitleConfigurations(Collections.singletonList(
                    new MediaItem.SubtitleConfiguration.Builder(Uri.parse(subtitleUrl))
                            .setMimeType(mime)
                            .setSelectionFlags(C.SELECTION_FLAG_DEFAULT)
                            .build()));
        }

        gruposAudio = Collections.emptyList();
        gruposLegenda = Collections.emptyList();
        cacheTracks = EMPTY_TRACKS;
        player.setMediaItem(item.build());
        player.prepare();
        if (startMs > 0) {
            player.seekTo(startMs);
        }
        player.setPlayWhenReady(true);
        atualizarCache();
        MAIN.removeCallbacks(ATUALIZAR_CACHE);
        MAIN.postDelayed(ATUALIZAR_CACHE, 250);
    }

    private static String mimeDaLegenda(String subtitleUrl) {
        String u = subtitleUrl.toLowerCase();
        int corte = u.indexOf('?');
        if (corte >= 0) {
            u = u.substring(0, corte);
        }
        if (u.endsWith(".srt")) {
            return "application/x-subrip";
        }
        if (u.endsWith(".ass") || u.endsWith(".ssa")) {
            return "text/x-ssa";
        }
        if (u.endsWith(".ttml") || u.endsWith(".xml")) {
            return "application/ttml+xml";
        }
        return "text/vtt";
    }

    private static void garantirSurface(Activity act) {
        View decor = act.getWindow().getDecorView();
        if (!(decor instanceof ViewGroup)) {
            return;
        }
        ViewGroup raiz = (ViewGroup) decor;
        if (surfaceView != null && surfaceView.getParent() == raiz) {
            return;
        }
        if (surfaceView == null) {
            surfaceView = new SurfaceView(act);
        } else if (surfaceView.getParent() instanceof ViewGroup) {
            ((ViewGroup) surfaceView.getParent()).removeView(surfaceView);
        }
        // Indice 0 e z-order padrao: o video fica atras da janela do
        // Slint, que desenha a interface por cima com fundo transparente.
        raiz.addView(surfaceView, 0, new FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT));
    }

    private static void parar() {
        MAIN.removeCallbacks(ATUALIZAR_CACHE);
        if (player != null) {
            try {
                player.stop();
            } catch (Throwable ignorado) {
            }
            try {
                player.clearVideoSurfaceView(surfaceView);
            } catch (Throwable ignorado) {
            }
            try {
                player.release();
            } catch (Throwable ignorado) {
            }
            player = null;
        }
        if (surfaceView != null && surfaceView.getParent() instanceof ViewGroup) {
            ((ViewGroup) surfaceView.getParent()).removeView(surfaceView);
        }
        surfaceView = null;
        gruposAudio = Collections.emptyList();
        gruposLegenda = Collections.emptyList();

        Activity act = activity;
        if (act != null) {
            Window janela = act.getWindow();
            if (formatoGuardado) {
                janela.setFormat(formatoAnterior);
                formatoGuardado = false;
            }
            janela.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            act.setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_PORTRAIT);
        }
        aplicarFullscreen(false);
    }

    private static void aplicarFullscreen(boolean valor) {
        Activity act = activity;
        if (act == null) {
            return;
        }
        View decor = act.getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            WindowInsetsController controlador = decor.getWindowInsetsController();
            if (controlador == null) {
                return;
            }
            if (valor) {
                controlador.setSystemBarsBehavior(
                        WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                controlador.hide(WindowInsets.Type.systemBars());
            } else {
                controlador.show(WindowInsets.Type.systemBars());
            }
        } else if (valor) {
            decor.setSystemUiVisibility(
                    View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                            | View.SYSTEM_UI_FLAG_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                            | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                            | View.SYSTEM_UI_FLAG_LAYOUT_STABLE);
        } else {
            decor.setSystemUiVisibility(View.SYSTEM_UI_FLAG_VISIBLE);
        }
    }

    private static void selecionar(List<Tracks.Group> grupos, int indice,
                                   int tipo, boolean podeDesligar) {
        if (player == null) {
            return;
        }
        TrackSelectionParameters.Builder params =
                player.getTrackSelectionParameters().buildUpon();
        if (indice < 0) {
            if (podeDesligar) {
                params.setTrackTypeDisabled(tipo, true);
                player.setTrackSelectionParameters(params.build());
            }
            return;
        }
        if (indice >= grupos.size()) {
            return;
        }
        params.setTrackTypeDisabled(tipo, false);
        params.setOverrideForType(new TrackSelectionOverride(
                grupos.get(indice).getMediaTrackGroup(), 0));
        player.setTrackSelectionParameters(params.build());
    }

    private static void atualizarCache() {
        if (player == null) {
            return;
        }
        cachePosicaoMs = Math.max(0, player.getCurrentPosition());
        long duracao = player.getDuration();
        cacheDuracaoMs = duracao == C.TIME_UNSET ? -1 : duracao;
        cacheBufferMs = Math.max(0, player.getBufferedPosition());
        cacheTocando = player.isPlaying();
    }

    private static void reconstruirTracks(Tracks tracks) {
        List<Tracks.Group> audio = new ArrayList<Tracks.Group>();
        List<Tracks.Group> legenda = new ArrayList<Tracks.Group>();
        for (Tracks.Group grupo : tracks.getGroups()) {
            if (grupo.getType() == C.TRACK_TYPE_AUDIO) {
                audio.add(grupo);
            } else if (grupo.getType() == C.TRACK_TYPE_TEXT) {
                legenda.add(grupo);
            }
        }
        gruposAudio = audio;
        gruposLegenda = legenda;
        cacheTracks = "{\"audio\":" + gruposJson(audio)
                + ",\"subtitle\":" + gruposJson(legenda) + "}";
    }

    private static String gruposJson(List<Tracks.Group> grupos) {
        StringBuilder sb = new StringBuilder("[");
        for (int i = 0; i < grupos.size(); i++) {
            Tracks.Group grupo = grupos.get(i);
            Format formato = grupo.length > 0 ? grupo.getTrackFormat(0) : null;
            String rotulo = formato != null ? formato.label : null;
            String idioma = formato != null ? formato.language : null;
            if (rotulo == null || rotulo.isEmpty()) {
                rotulo = (idioma != null && !idioma.isEmpty())
                        ? idioma
                        : ("faixa " + (i + 1));
            }
            if (i > 0) {
                sb.append(',');
            }
            sb.append("{\"label\":\"").append(escaparJson(rotulo))
                    .append("\",\"language\":\"")
                    .append(escaparJson(idioma == null ? "" : idioma))
                    .append("\",\"selected\":")
                    .append(grupo.isSelected())
                    .append('}');
        }
        return sb.append(']').toString();
    }

    private static String escaparJson(String texto) {
        StringBuilder sb = new StringBuilder(texto.length());
        for (int i = 0; i < texto.length(); i++) {
            char c = texto.charAt(i);
            switch (c) {
                case '"':
                    sb.append("\\\"");
                    break;
                case '\\':
                    sb.append("\\\\");
                    break;
                case '\n':
                    sb.append("\\n");
                    break;
                case '\r':
                    sb.append("\\r");
                    break;
                case '\t':
                    sb.append("\\t");
                    break;
                default:
                    if (c < 0x20) {
                        sb.append(String.format("\\u%04x", (int) c));
                    } else {
                        sb.append(c);
                    }
            }
        }
        return sb.toString();
    }
}
