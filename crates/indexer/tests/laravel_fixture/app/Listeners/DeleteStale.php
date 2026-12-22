<?php
namespace App\Listeners;
use App\Events\ScanDone;
class DeleteStale {
    public function handle(ScanDone $event): void {}
}
