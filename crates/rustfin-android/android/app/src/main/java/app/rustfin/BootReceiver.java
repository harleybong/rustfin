package app.rustfin;

import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;

import java.io.File;

// Depois de reiniciar o aparelho, downloads incompletos com
// especificacao gravada voltam pela fila. O Android pode recusar
// servico em primeiro plano direto do boot em algumas versoes, entao
// o caminho e um job persistido com rede, que pede a retomada quando
// o sistema deixar. Se os dois forem recusados, abrir o app retoma.
public final class BootReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        ResumeJobService.schedule(context);
    }

    public static final class ResumeJobService extends JobService {
        public static void schedule(Context context) {
            try {
                JobScheduler scheduler = context.getSystemService(JobScheduler.class);
                if (scheduler == null) {
                    return;
                }
                JobInfo job = new JobInfo.Builder(4210,
                        new ComponentName(context, ResumeJobService.class))
                        .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                        .setPersisted(true)
                        .build();
                scheduler.schedule(job);
            } catch (Exception ignored) {
            }
        }

        @Override
        public boolean onStartJob(JobParameters params) {
            File dir = new File(getFilesDir(), "downloads");
            File[] specs = dir.listFiles((d, name) -> name.endsWith(".job"));
            if (specs != null) {
                for (File spec : specs) {
                    String name = spec.getName();
                    String id = name.substring(0, name.length() - 4);
                    Intent start = new Intent(this, DownloadService.class);
                    start.setAction(DownloadService.ACTION_START);
                    start.putExtra("id", id);
                    try {
                        startForegroundService(start);
                    } catch (Exception ignored) {
                        // Sistema recusou agora; abrir o app retoma.
                    }
                }
            }
            jobFinished(params, false);
            return false;
        }

        @Override
        public boolean onStopJob(JobParameters params) {
            return false;
        }
    }
}
