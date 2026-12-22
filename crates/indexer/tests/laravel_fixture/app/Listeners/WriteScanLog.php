<?php
namespace App\Listeners;
use App\Events\ScanDone;
class WriteScanLog {
    public function handle(ScanDone $event): void {}
}
