package app.rustfin;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.Authenticator;
import java.net.HttpURLConnection;
import java.net.InetSocketAddress;
import java.net.PasswordAuthentication;
import java.net.Proxy;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.HashMap;
import java.util.Map;
import java.util.Properties;

// Download em segundo plano de verdade: servico em primeiro plano com
// notificacao propria do RustFin, progresso e acoes pausar, retomar e
// cancelar. O servico baixa sozinho, entao continua com o app fechado
// ou em outra tela. A especificacao de cada download fica em
// downloads/<id>.job e o progresso em <arquivo>.status, que a tela le
// sem polling rapido e que o receptor de boot usa para retomar.
public final class DownloadService extends Service {
    public static final String ACTION_START = "app.rustfin.download.START";
    public static final String ACTION_PAUSE = "app.rustfin.download.PAUSE";
    public static final String ACTION_CANCEL = "app.rustfin.download.CANCEL";
    private static final String CHANNEL = "rustfin_downloads";

    private static final class Job {
        String id;
        String url;
        String path;
        String title;
        // Proxy SOCKS5 da tailnet, so em memoria: a senha nunca vai
        // para o arquivo da especificacao. Retomada depois de morte do
        // processo volta direta, que e o retorno seguro.
        String proxyAddr;
        String proxyUser;
        String proxyPass;
        volatile boolean pause;
        volatile boolean cancel;
        long done;
        long total;
    }

    private final ArrayDeque<Job> queue = new ArrayDeque<>();
    private final Map<String, Job> jobs = new HashMap<>();
    private Thread worker;
    private Job current;

    public static File specFile(Context ctx, String id) {
        return new File(new File(ctx.getFilesDir(), "downloads"), id + ".job");
    }

    public static void writeSpec(Context ctx, String id, String url, String path, String title) {
        try {
            File spec = specFile(ctx, id);
            spec.getParentFile().mkdirs();
            Properties p = new Properties();
            p.setProperty("url", url);
            p.setProperty("path", path);
            p.setProperty("title", title);
            try (OutputStream out = new FileOutputStream(spec)) {
                p.store(out, "rustfin");
            }
        } catch (Exception ignored) {
        }
    }

    private Job readSpec(String id) {
        try {
            Properties p = new Properties();
            try (InputStream in = new FileInputStream(specFile(this, id))) {
                p.load(in);
            }
            Job job = new Job();
            job.id = id;
            job.url = p.getProperty("url", "");
            job.path = p.getProperty("path", "");
            job.title = p.getProperty("title", id);
            return job.url.isEmpty() || job.path.isEmpty() ? null : job;
        } catch (Exception e) {
            return null;
        }
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        createChannel();
        if (intent == null) {
            stopIfIdle();
            return START_STICKY;
        }
        String action = intent.getAction();
        String id = intent.getStringExtra("id");
        if (id == null) {
            stopIfIdle();
            return START_STICKY;
        }
        if (ACTION_PAUSE.equals(action)) {
            Job job = jobs.get(id);
            if (job != null) {
                job.pause = true;
            }
            return START_STICKY;
        }
        if (ACTION_CANCEL.equals(action)) {
            Job job = jobs.get(id);
            if (job != null) {
                job.cancel = true;
                job.pause = false;
            } else {
                Job spec = readSpec(id);
                if (spec != null) {
                    finishCancelled(spec);
                }
                stopIfIdle();
            }
            return START_STICKY;
        }
        // START: especificacao ja gravada por quem pediu.
        Job job = jobs.get(id);
        if (job == null) {
            job = readSpec(id);
            if (job == null) {
                stopIfIdle();
                return START_STICKY;
            }
            jobs.put(id, job);
            queue.add(job);
        }
        String proxyAddr = intent.getStringExtra("proxyAddr");
        if (proxyAddr != null && !proxyAddr.isEmpty()) {
            job.proxyAddr = proxyAddr;
            job.proxyUser = intent.getStringExtra("proxyUser");
            job.proxyPass = intent.getStringExtra("proxyPass");
        }
        job.pause = false;
        job.cancel = false;
        startForegroundFor(job, "Baixando");
        ensureWorker();
        return START_STICKY;
    }

    private synchronized void ensureWorker() {
        if (worker != null && worker.isAlive()) {
            return;
        }
        worker = new Thread(this::runQueue, "rustfin-download");
        worker.start();
    }

    private void runQueue() {
        while (true) {
            Job job;
            synchronized (this) {
                job = queue.poll();
                current = job;
            }
            if (job == null) {
                break;
            }
            download(job);
            synchronized (this) {
                jobs.remove(job.id);
                current = null;
            }
        }
        stopForeground(STOP_FOREGROUND_DETACH);
        stopSelf();
    }

    private void download(Job job) {
        boolean concluido = attempt(job);
        // Rota da tailnet falhou: uma tentativa direta, retomando dos
        // bytes ja gravados, antes de declarar pausa por rede.
        if (!concluido && job.proxyAddr != null && !job.proxyAddr.isEmpty()
                && !job.pause && !job.cancel) {
            job.proxyAddr = null;
            job.proxyUser = null;
            job.proxyPass = null;
            attempt(job);
        }
    }

    /** Verdadeiro quando terminou, pausou ou cancelou sem precisar de outra rota. */
    private boolean attempt(Job job) {
        File file = new File(job.path);
        file.getParentFile().mkdirs();
        long already = file.exists() ? file.length() : 0;
        job.done = already;
        writeStatus(job, "downloading");
        HttpURLConnection conn = null;
        try {
            Proxy proxy = proxyOf(job);
            conn = proxy == null
                    ? (HttpURLConnection) new URL(job.url).openConnection()
                    : (HttpURLConnection) new URL(job.url).openConnection(proxy);
            conn.setConnectTimeout(10000);
            conn.setReadTimeout(30000);
            if (already > 0) {
                conn.setRequestProperty("Range", "bytes=" + already + "-");
            }
            int code = conn.getResponseCode();
            if (code >= 300) {
                if (job.proxyAddr != null && !job.proxyAddr.isEmpty()) {
                    return false;
                }
                writeStatus(job, "failed");
                notifyDone(job, "Download falhou");
                return true;
            }
            boolean append = code == 206 && already > 0;
            long length = conn.getContentLengthLong();
            job.total = length > 0 ? (append ? already + length : length) : 0;
            if (!append) {
                job.done = 0;
            }
            long lastNotify = 0;
            long lastStatus = 0;
            try (InputStream in = conn.getInputStream();
                 FileOutputStream out = new FileOutputStream(file, append)) {
                byte[] buffer = new byte[64 * 1024];
                int read;
                while ((read = in.read(buffer)) != -1) {
                    if (job.cancel) {
                        out.close();
                        finishCancelled(job);
                        return true;
                    }
                    if (job.pause) {
                        out.flush();
                        writeStatus(job, "paused");
                        notifyPaused(job);
                        return true;
                    }
                    out.write(buffer, 0, read);
                    job.done += read;
                    long now = System.currentTimeMillis();
                    if (now - lastStatus > 500) {
                        lastStatus = now;
                        writeStatus(job, "downloading");
                    }
                    if (now - lastNotify > 1000) {
                        lastNotify = now;
                        startForegroundFor(job, "Baixando");
                    }
                }
                out.flush();
            }
            if (job.total > 0 && job.done < job.total) {
                if (job.proxyAddr != null && !job.proxyAddr.isEmpty()) {
                    return false;
                }
                writeStatus(job, "paused");
                notifyPaused(job);
                return true;
            }
            job.total = job.done;
            writeStatus(job, "done");
            specFile(this, job.id).delete();
            notifyDone(job, "Download concluído");
            return true;
        } catch (Exception e) {
            if (job.cancel) {
                finishCancelled(job);
                return true;
            }
            if (job.proxyAddr != null && !job.proxyAddr.isEmpty()) {
                return false;
            }
            // Rede caiu: fica pausado e retomavel de onde parou.
            writeStatus(job, "paused");
            notifyPaused(job);
            return true;
        } finally {
            if (conn != null) {
                conn.disconnect();
            }
        }
    }

    private Proxy proxyOf(Job job) {
        if (job.proxyAddr == null || job.proxyAddr.isEmpty()) {
            return null;
        }
        int corte = job.proxyAddr.lastIndexOf(':');
        if (corte <= 0) {
            return null;
        }
        try {
            int porta = Integer.parseInt(job.proxyAddr.substring(corte + 1));
            final String user = job.proxyUser == null ? "" : job.proxyUser;
            final String pass = job.proxyPass == null ? "" : job.proxyPass;
            if (!user.isEmpty()) {
                Authenticator.setDefault(new Authenticator() {
                    @Override
                    protected PasswordAuthentication getPasswordAuthentication() {
                        return new PasswordAuthentication(user, pass.toCharArray());
                    }
                });
            }
            return new Proxy(Proxy.Type.SOCKS,
                    new InetSocketAddress(job.proxyAddr.substring(0, corte), porta));
        } catch (Exception e) {
            return null;
        }
    }

    private void finishCancelled(Job job) {
        new File(job.path).delete();
        specFile(this, job.id).delete();
        writeStatus(job, "cancelled");
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            nm.cancel(notificationId(job.id));
        }
    }

    private void writeStatus(Job job, String status) {
        try {
            File statusFile = new File(job.path + ".status");
            String text = status + "\n" + job.done + "\n" + job.total + "\n";
            try (FileOutputStream out = new FileOutputStream(statusFile)) {
                out.write(text.getBytes(StandardCharsets.UTF_8));
            }
        } catch (Exception ignored) {
        }
    }

    private int notificationId(String id) {
        return 4200 + Math.abs(id.hashCode() % 1000);
    }

    private PendingIntent actionIntent(String action, String id) {
        Intent intent = new Intent(this, DownloadService.class);
        intent.setAction(action);
        intent.putExtra("id", id);
        return PendingIntent.getService(this, (action + id).hashCode(), intent,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
    }

    private Notification.Builder builder(Job job, String text) {
        Intent open = new Intent(this, android.app.NativeActivity.class);
        PendingIntent content = PendingIntent.getActivity(this, job.id.hashCode(), open,
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE);
        Notification.Builder b = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle("RustFin")
                .setContentText(text + ": " + job.title)
                .setContentIntent(content)
                .setOnlyAlertOnce(true);
        if (job.total > 0) {
            int pct = (int) Math.min(100, job.done * 100 / job.total);
            b.setProgress(100, pct, false);
            b.setSubText(pct + "%");
        } else {
            b.setProgress(0, 0, true);
        }
        return b;
    }

    private void startForegroundFor(Job job, String text) {
        Notification notification = builder(job, text)
                .addAction(new Notification.Action.Builder(null, "Pausar",
                        actionIntent(ACTION_PAUSE, job.id)).build())
                .addAction(new Notification.Action.Builder(null, "Cancelar",
                        actionIntent(ACTION_CANCEL, job.id)).build())
                .setOngoing(true)
                .build();
        try {
            if (Build.VERSION.SDK_INT >= 34) {
                startForeground(notificationId(job.id), notification,
                        ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
            } else {
                startForeground(notificationId(job.id), notification);
            }
        } catch (Exception ignored) {
            NotificationManager nm = getSystemService(NotificationManager.class);
            if (nm != null) {
                nm.notify(notificationId(job.id), notification);
            }
        }
    }

    private void notifyPaused(Job job) {
        Notification notification = builder(job, "Download pausado")
                .addAction(new Notification.Action.Builder(null, "Retomar",
                        actionIntent(ACTION_START, job.id)).build())
                .addAction(new Notification.Action.Builder(null, "Cancelar",
                        actionIntent(ACTION_CANCEL, job.id)).build())
                .setOngoing(false)
                .build();
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            nm.notify(notificationId(job.id), notification);
        }
    }

    private void notifyDone(Job job, String text) {
        Notification notification = builder(job, text)
                .setProgress(0, 0, false)
                .setOngoing(false)
                .setAutoCancel(true)
                .build();
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null) {
            nm.notify(notificationId(job.id), notification);
        }
    }

    private void createChannel() {
        NotificationManager nm = getSystemService(NotificationManager.class);
        if (nm != null && nm.getNotificationChannel(CHANNEL) == null) {
            nm.createNotificationChannel(new NotificationChannel(
                    CHANNEL, "Downloads do RustFin", NotificationManager.IMPORTANCE_LOW));
        }
    }

    private void stopIfIdle() {
        synchronized (this) {
            if (current == null && queue.isEmpty()) {
                stopSelf();
            }
        }
    }
}
