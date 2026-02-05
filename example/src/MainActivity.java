package rust.android;

import android.app.Activity;
import android.os.Bundle;
import android.widget.Button;
import android.widget.LinearLayout;
import android.view.View;
import android.Manifest;
import android.content.pm.PackageManager;
import android.widget.Toast;
import android.os.Build;

public class MainActivity extends Activity {
    static {System.loadLibrary("android_media_example");}
    private native void run();
    private static final int REQUEST_RECORD_AUDIO_PERMISSION = 200;
    private boolean permissionGranted = false;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        LinearLayout layout = new LinearLayout(this);
        layout.setOrientation(LinearLayout.VERTICAL);
        layout.setGravity(android.view.Gravity.CENTER_VERTICAL);
        layout.setPadding(50, 50, 50, 50);

        Button runButton = new Button(this);
        runButton.setText("运行");
        runButton.setOnClickListener(v -> checkPermissionAndRun());

        layout.addView(runButton);
        setContentView(layout);
    }

    private void checkPermissionAndRun() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.M) {
            if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
                run();
            } else {
                requestPermissions(new String[]{Manifest.permission.RECORD_AUDIO}, REQUEST_RECORD_AUDIO_PERMISSION);
            }
        } else {
            run();
        }
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] grantResults) {
        if (requestCode == REQUEST_RECORD_AUDIO_PERMISSION) {
            if (grantResults.length > 0 && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
                run();
            } else {
                Toast.makeText(this, "需要麦克风权限才能运行", Toast.LENGTH_SHORT).show();
            }
        }
    }
}