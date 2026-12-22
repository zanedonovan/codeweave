<?php
namespace App\Listeners;
use App\Events\SongLiked;
class LoveTrack {
    public function handle(SongLiked $event): void {}
}
