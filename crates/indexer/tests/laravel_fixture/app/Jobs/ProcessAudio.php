<?php
namespace App\Jobs;
use App\Services\AudioService;
class ProcessAudio implements ShouldQueue {
    public function handle(AudioService $svc): void {}
}
