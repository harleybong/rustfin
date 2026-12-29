package app.rustfin;

import android.app.Activity;
import android.content.Intent;
import androidx.core.content.FileProvider;
import java.io.File;
import android.content.pm.ActivityInfo;
import android.graphics.Bitmap;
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
import androidx.media3.datasource.DataSource;
import androidx.media3.datasource.DataSpec;
import androidx.media3.datasource.DefaultDataSource;
import androidx.media3.datasource.HttpDataSource;
import androidx.media3.datasource.TransferListener;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Authenticator;
import java.net.HttpURLConnection;
import java.net.InetSocketAddress;
import java.net.PasswordAuthentication;
import java.net.Proxy;
import java.net.URL;
import java.util.ArrayList;
import java.util.Collections;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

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
    // Recuperacao de erro de runtime: uma tentativa por reproducao,
    // sem loop. Posicao inicial guardada para o caso de o erro vir
    // antes de o player reportar posicao.
    private static boolean recuperacaoRuntimeTentada;
    private static long posicaoInicialMs;

    // Cache lido pelo Rust de qualquer thread.
    private static volatile long cachePosicaoMs;
    private static volatile long cacheDuracaoMs = -1;
    private static volatile long cacheBufferMs;
    private static volatile boolean cacheTocando;
    private static volatile String cacheErro = "";
    private static volatile boolean cacheEnded;
    private static volatile String cacheCue = "";
    private static volatile long cacheCueImageVersion;
    private static volatile String cacheCueImagePath = "";
    private static volatile long cueImageGeneration;
    private static Bitmap ultimoCueBitmap;
    private static final ExecutorService CUE_IMAGE_EXECUTOR =
            Executors.newSingleThreadExecutor();
    // Proxy SOCKS5 do no Tailscale embutido, so em memoria. Vazio e
    // caminho direto, o padrao com a opcao desligada.
    private static volatile String proxyAddr = "";
    private static volatile String proxyUser = "";
    private static volatile String proxyPass = "";
    private static String proxyDoPlayer = "";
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
                cacheErro = detalheErro(error);
                cacheTocando = false;
                // Erro de runtime inesperado do Media3, o da tela
                // preta ao retomar de posicao salva: uma unica
                // recuperacao com prepare na posicao atual, no
                // padrao da documentacao de tratamento de erro.
                // Segunda falha fica no cacheErro, sem loop.
                if (!recuperacaoRuntimeTentada && player != null
                        && erroRuntime(error)) {
                    recuperacaoRuntimeTentada = true;
                    long posicao = Math.max(0, player.getCurrentPosition());
                    if (posicao <= 0 && posicaoInicialMs > 0) {
                        posicao = posicaoInicialMs;
                    }
                    player.seekTo(posicao);
                    player.prepare();
                    player.setPlayWhenReady(true);
                }
            } catch (Throwable ignorado) {
            }
        }

        @Override
        public void onCues(CueGroup cueGroup) {
            try {
                StringBuilder sb = new StringBuilder();
                Bitmap bitmap = null;
                for (Cue cue : cueGroup.cues) {
                    if (cue.text != null && cue.text.length() > 0) {
                        if (sb.length() > 0) {
                            sb.append('\n');
                        }
                        sb.append(cue.text);
                    }
                    if (bitmap == null && cue.bitmap != null) {
                        bitmap = cue.bitmap;
                    }
                }
                cacheCue = sb.toString();
                atualizarCueImagem(bitmap);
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
            if (isPlaying) {
                cacheErro = "";
            }
        }

        @Override
        public void onPlaybackStateChanged(int playbackState) {
            try {
                cacheEnded = playbackState == Player.STATE_ENDED;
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

    public static void play(String url, String subtitleUrl,
                            String subtitleMime, long startMs) {
        play(url, subtitleUrl, subtitleMime, startMs, "", "");
    }

    public static void play(final String url, final String subtitleUrl,
                            final String subtitleMime, final long startMs,
                            final String subtitleLabel,
                            final String subtitleLanguage) {
        try {
            cacheErro = "";
            cacheCue = "";
            limparCueImagem();
            MAIN.post(new Runnable() {
                @Override
                public void run() {
                    try {
                        tocar(url, subtitleUrl, subtitleMime, startMs, false,
                                subtitleLabel, subtitleLanguage);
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

    /** Musica: sem superficie de video e sem girar a tela. */
    public static void playAudio(final String url, final long startMs) {
        try {
            cacheErro = "";
            cacheCue = "";
            limparCueImagem();
            cacheEnded = false;
            MAIN.post(new Runnable() {
                @Override
                public void run() {
                    try {
                        tocar(url, "", "", startMs, true, "", "");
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

    /**
     * Rota do trafego do servidor: endereco SOCKS5 local do no
     * Tailscale embutido, ou vazio para caminho direto. A senha so
     * vive em memoria. Vale para o player e para os downloads novos.
     */
    public static void setProxy(String addr, String user, String pass) {
        proxyAddr = addr == null ? "" : addr;
        proxyUser = user == null ? "" : user;
        proxyPass = pass == null ? "" : pass;
        aplicarAutenticador();
    }

    private static void aplicarAutenticador() {
        final String user = proxyUser;
        final String pass = proxyPass;
        if (proxyAddr.isEmpty() || user.isEmpty()) {
            Authenticator.setDefault(null);
            return;
        }
        Authenticator.setDefault(new Authenticator() {
            @Override
            protected PasswordAuthentication getPasswordAuthentication() {
                return new PasswordAuthentication(user, pass.toCharArray());
            }
        });
    }

    static Proxy proxyAtual() {
        String addr = proxyAddr;
        if (addr == null || addr.isEmpty()) {
            return null;
        }
        int corte = addr.lastIndexOf(':');
        if (corte <= 0) {
            return null;
        }
        try {
            int porta = Integer.parseInt(addr.substring(corte + 1));
            return new Proxy(Proxy.Type.SOCKS,
                    new InetSocketAddress(addr.substring(0, corte), porta));
        } catch (Throwable ignorado) {
            return null;
        }
    }

    /** Abre uma URL no navegador do aparelho, login da tailnet. */
    public static void openUrl(final String url) {
        postar(new Runnable() {
            @Override
            public void run() {
                Activity act = activity;
                if (act == null || url == null || url.isEmpty()) {
                    return;
                }
                Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                act.startActivity(intent);
            }
        });
    }

    /** Copia texto para a area de transferencia, codigo de login. */
    public static void copyText(final String text) {
        postar(new Runnable() {
            @Override
            public void run() {
                Activity act = activity;
                if (act == null || text == null) {
                    return;
                }
                android.content.ClipboardManager clipboard =
                        (android.content.ClipboardManager) act.getSystemService(
                                android.content.Context.CLIPBOARD_SERVICE);
                if (clipboard != null) {
                    clipboard.setPrimaryClip(
                            android.content.ClipData.newPlainText("RustFin", text));
                }
            }
        });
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
        cacheEnded = false;
        cachePosicaoMs = 0;
        cacheDuracaoMs = -1;
        cacheBufferMs = 0;
        cacheCue = "";
        limparCueImagem();
        cacheTracks = EMPTY_TRACKS;
        postar(new Runnable() {
            @Override
            public void run() {
                parar();
            }
        });
    }

    public static void seekTo(final long ms) {
        cacheEnded = false;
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

    /** Fim da faixa ou do filme, para a fila avancar. */
    public static boolean ended() {
        return cacheEnded;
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

    /** Versao da imagem da legenda atual, muda a cada cue nova. */
    public static long cueImageVersion() {
        return cacheCueImageVersion;
    }

    /** PNG em cache da cue de imagem atual, ou texto vazio. */
    public static String cueImagePath() {
        String path = cacheCueImagePath;
        return path == null ? "" : path;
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
                // Proxy so no intent em memoria, nunca no arquivo do
                // download: a senha do SOCKS5 nao vai para o disco.
                if (!proxyAddr.isEmpty()) {
                    intent.putExtra("proxyAddr", proxyAddr);
                    intent.putExtra("proxyUser", proxyUser);
                    intent.putExtra("proxyPass", proxyPass);
                }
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

    private static void limparCueImagem() {
        ultimoCueBitmap = null;
        cueImageGeneration++;
        cacheCueImagePath = "";
        cacheCueImageVersion++;
    }

    private static void atualizarCueImagem(final Bitmap bitmap) {
        if (bitmap == ultimoCueBitmap) {
            return;
        }
        ultimoCueBitmap = bitmap;
        final long generation = ++cueImageGeneration;
        if (bitmap == null) {
            cacheCueImagePath = "";
            cacheCueImageVersion++;
            return;
        }
        final Activity act = activity;
        if (act == null) {
            return;
        }
        // PNG fora da thread principal, em fila unica para uma cue
        // antiga nao publicar depois da nova. O Rust so le o arquivo
        // quando a versao muda, depois da escrita pronta.
        CUE_IMAGE_EXECUTOR.execute(new Runnable() {
            @Override
            public void run() {
                try {
                    File dir = act.getCacheDir();
                    File tmp = new File(dir, "rustfin-cue.tmp.png");
                    File out = new File(dir, "rustfin-cue.png");
                    java.io.FileOutputStream stream =
                            new java.io.FileOutputStream(tmp);
                    try {
                        bitmap.compress(Bitmap.CompressFormat.PNG, 100, stream);
                    } finally {
                        stream.close();
                    }
                    if (!tmp.renameTo(out)) {
                        java.nio.file.Files.copy(tmp.toPath(), out.toPath(),
                                java.nio.file.StandardCopyOption.REPLACE_EXISTING);
                        tmp.delete();
                    }
                    if (generation == cueImageGeneration) {
                        cacheCueImagePath = out.getAbsolutePath();
                        cacheCueImageVersion++;
                    }
                } catch (Throwable ignorado) {
                }
            }
        });
    }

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

    /** Erro com codigo e causa raiz, para a tela e o diagnostico. */
    private static String detalheErro(PlaybackException error) {
        String msg = error.getMessage();
        StringBuilder sb = new StringBuilder();
        sb.append((msg == null || msg.isEmpty())
                ? "erro de reproducao" : msg);
        sb.append(" (codigo ").append(error.errorCode);
        Throwable causa = error.getCause();
        Throwable raiz = null;
        while (causa != null) {
            raiz = causa;
            causa = causa.getCause();
        }
        if (raiz != null) {
            sb.append(", causa ").append(raiz.getClass().getSimpleName());
            String causaMsg = raiz.getMessage();
            if (causaMsg != null && !causaMsg.isEmpty()) {
                sb.append(": ").append(causaMsg);
            }
        }
        return sb.append(')').toString();
    }

    private static boolean erroRuntime(PlaybackException error) {
        if (error.errorCode
                == PlaybackException.ERROR_CODE_FAILED_RUNTIME_CHECK) {
            return true;
        }
        String msg = error.getMessage();
        return msg != null && msg.contains("Unexpected runtime error");
    }

    private static void tocar(String url, String subtitleUrl,
                              String subtitleMime, long startMs, boolean audioOnly,
                              String subtitleLabel, String subtitleLanguage) {
        Activity act = activity;
        if (act == null) {
            cacheErro = "PlayerBridge.init nao foi chamado";
            return;
        }
        if (url == null || url.isEmpty()) {
            cacheErro = "url vazia";
            return;
        }

        Window janela = act.getWindow();
        if (!audioOnly) {
            garantirSurface(act);
            if (!formatoGuardado) {
                formatoAnterior = janela.getAttributes().format;
                formatoGuardado = true;
            }
            janela.setFormat(PixelFormat.TRANSLUCENT);
            janela.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            act.setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE);
            aplicarFullscreen(fullscreen);
        }

        // Rota mudou, proxy ligado ou desligado: o motor renasce com a
        // fabrica de dados certa. Sem proxy e o motor de sempre.
        String rota = proxyAddr;
        if (player != null && !rota.equals(proxyDoPlayer)) {
            try {
                player.release();
            } catch (Throwable ignorado) {
            }
            player = null;
        }
        if (player == null) {
            ExoPlayer.Builder builder = new ExoPlayer.Builder(act);
            if (!rota.isEmpty()) {
                DataSource.Factory http = new DataSource.Factory() {
                    @Override
                    public DataSource createDataSource() {
                        return new ProxyHttpDataSource();
                    }
                };
                builder.setMediaSourceFactory(new DefaultMediaSourceFactory(
                        new DefaultDataSource.Factory(act, http)));
            }
            player = builder.build();
            player.addListener(LISTENER);
            proxyDoPlayer = rota;
        }
        if (!audioOnly) {
            player.setVideoSurfaceView(surfaceView);
        }
        cacheEnded = false;

        MediaItem.Builder item = new MediaItem.Builder().setUri(Uri.parse(url));
        if (subtitleUrl != null && !subtitleUrl.isEmpty()) {
            String mime = (subtitleMime != null && !subtitleMime.isEmpty())
                    ? subtitleMime
                    : mimeDaLegenda(subtitleUrl);
            item.setSubtitleConfigurations(Collections.singletonList(
                    new MediaItem.SubtitleConfiguration.Builder(Uri.parse(subtitleUrl))
                            .setMimeType(mime)
                            .setLabel(subtitleLabel == null ? "" : subtitleLabel)
                            .setLanguage(subtitleLanguage == null ? "" : subtitleLanguage)
                            .setSelectionFlags(C.SELECTION_FLAG_DEFAULT)
                            .build()));
        }

        gruposAudio = Collections.emptyList();
        gruposLegenda = Collections.emptyList();
        cacheTracks = EMPTY_TRACKS;
        recuperacaoRuntimeTentada = false;
        posicaoInicialMs = Math.max(0, startMs);
        // Posicao inicial vai no setMediaItem, nao em seekTo logo
        // depois do prepare: seek antes de o player ficar pronto
        // derrubava a retomada de posicao salva com erro de runtime
        // e tela preta. O Media3 trata a posicao inicial dentro da
        // preparacao da fonte.
        player.setMediaItem(item.build(), posicaoInicialMs);
        player.prepare();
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
        recuperacaoRuntimeTentada = false;
        posicaoInicialMs = 0;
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

    /**
     * Fonte HTTP do player com o proxy SOCKS5 do no Tailscale. So entra
     * quando a rota esta ligada; desligada, o Media3 usa a fonte dele.
     * O nome do servidor resolve no outro lado do SOCKS5, entao o nome
     * MagicDNS funciona. Redirecionamento e faixa de bytes seguem o
     * comportamento que o extrator espera.
     */
    private static final class ProxyHttpDataSource implements HttpDataSource {
        private final Map<String, String> requestProperties = new HashMap<>();
        private final List<TransferListener> listeners = new ArrayList<>();
        private HttpURLConnection connection;
        private InputStream input;
        private Uri uri;
        private int responseCode;
        private long bytesRemaining;
        private boolean opened;

        @Override
        public void setRequestProperty(String name, String value) {
            requestProperties.put(name, value);
        }

        @Override
        public void clearRequestProperty(String name) {
            requestProperties.remove(name);
        }

        @Override
        public void clearAllRequestProperties() {
            requestProperties.clear();
        }

        @Override
        public int getResponseCode() {
            return responseCode;
        }

        @Override
        public Map<String, List<String>> getResponseHeaders() {
            if (connection == null) {
                return Collections.emptyMap();
            }
            Map<String, List<String>> headers = connection.getHeaderFields();
            return headers == null ? Collections.emptyMap() : headers;
        }

        @Override
        public void addTransferListener(TransferListener transferListener) {
            listeners.add(transferListener);
        }

        @Override
        public long open(DataSpec dataSpec) throws HttpDataSourceException {
            uri = dataSpec.uri;
            long position = dataSpec.position;
            bytesRemaining = dataSpec.length;
            try {
                URL url = new URL(dataSpec.uri.toString());
                for (int redirect = 0; redirect <= 5; redirect++) {
                    Proxy proxy = proxyAtual();
                    connection = proxy == null
                            ? (HttpURLConnection) url.openConnection()
                            : (HttpURLConnection) url.openConnection(proxy);
                    connection.setConnectTimeout(10000);
                    connection.setReadTimeout(30000);
                    connection.setInstanceFollowRedirects(false);
                    connection.setRequestMethod(
                            DataSpec.getStringForHttpMethod(dataSpec.httpMethod));
                    for (Map.Entry<String, String> header
                            : dataSpec.httpRequestHeaders.entrySet()) {
                        connection.setRequestProperty(header.getKey(), header.getValue());
                    }
                    for (Map.Entry<String, String> header : requestProperties.entrySet()) {
                        connection.setRequestProperty(header.getKey(), header.getValue());
                    }
                    if (position > 0 || bytesRemaining != -1) {
                        String range = "bytes=" + position + "-";
                        if (bytesRemaining != -1) {
                            range += (position + bytesRemaining - 1);
                        }
                        connection.setRequestProperty("Range", range);
                    }
                    if (!dataSpec.isFlagSet(DataSpec.FLAG_ALLOW_GZIP)) {
                        connection.setRequestProperty("Accept-Encoding", "identity");
                    }
                    if (dataSpec.httpBody != null) {
                        connection.setDoOutput(true);
                        connection.setFixedLengthStreamingMode(dataSpec.httpBody.length);
                        try (OutputStream out = connection.getOutputStream()) {
                            out.write(dataSpec.httpBody);
                        }
                    }
                    responseCode = connection.getResponseCode();
                    if (responseCode == 301 || responseCode == 302 || responseCode == 303
                            || responseCode == 307 || responseCode == 308) {
                        String location = connection.getHeaderField("Location");
                        connection.disconnect();
                        connection = null;
                        if (location == null) {
                            throw new IOException("redirecionamento sem destino");
                        }
                        url = new URL(url, location);
                        uri = Uri.parse(url.toString());
                        continue;
                    }
                    break;
                }
                if (responseCode < 200 || responseCode >= 300) {
                    throw new HttpDataSourceException(
                            "HTTP " + responseCode, dataSpec,
                            HttpDataSourceException.TYPE_OPEN);
                }
                if (position > 0 && responseCode == 200) {
                    // Servidor ignorou a faixa: pula os bytes na mao.
                    input = connection.getInputStream();
                    long skipped = 0;
                    while (skipped < position) {
                        long step = input.skip(position - skipped);
                        if (step <= 0) {
                            if (input.read() == -1) {
                                break;
                            }
                            step = 1;
                        }
                        skipped += step;
                    }
                } else {
                    input = connection.getInputStream();
                }
                long length = connection.getContentLengthLong();
                if (bytesRemaining == -1 && length > 0) {
                    bytesRemaining = responseCode == 206 ? length : length - position;
                }
                opened = true;
                for (TransferListener listener : listeners) {
                    listener.onTransferStart(this, dataSpec, true);
                }
                return bytesRemaining;
            } catch (HttpDataSourceException e) {
                closeQuietly();
                throw e;
            } catch (IOException e) {
                closeQuietly();
                throw new HttpDataSourceException(e, dataSpec,
                        HttpDataSourceException.TYPE_OPEN);
            }
        }

        @Override
        public int read(byte[] buffer, int offset, int length)
                throws HttpDataSourceException {
            if (length == 0) {
                return 0;
            }
            if (bytesRemaining == 0) {
                return -1;
            }
            try {
                int toRead = bytesRemaining == -1
                        ? length
                        : (int) Math.min(length, bytesRemaining);
                int read = input.read(buffer, offset, toRead);
                if (read == -1) {
                    return -1;
                }
                if (bytesRemaining != -1) {
                    bytesRemaining -= read;
                }
                for (TransferListener listener : listeners) {
                    listener.onBytesTransferred(this, null, true, read);
                }
                return read;
            } catch (IOException e) {
                throw new HttpDataSourceException(e, null,
                        HttpDataSourceException.TYPE_READ);
            }
        }

        @Override
        public Uri getUri() {
            return uri;
        }

        @Override
        public void close() {
            closeQuietly();
        }

        private void closeQuietly() {
            if (opened) {
                for (TransferListener listener : listeners) {
                    listener.onTransferEnd(this, null, true);
                }
                opened = false;
            }
            if (input != null) {
                try {
                    input.close();
                } catch (IOException ignorado) {
                }
                input = null;
            }
            if (connection != null) {
                connection.disconnect();
                connection = null;
            }
        }
    }
}
