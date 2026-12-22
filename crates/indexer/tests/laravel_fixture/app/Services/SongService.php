<?php
namespace App\Services;
use App\Events\SongLiked;
use App\Events\LibraryChanged;
use App\Events\ScanDone;
use App\Events\OwnerTest;
use App\Events\UserTest;
use App\Jobs\ProcessAudio;
class SongService {
    public function like(int $id): void { event(new SongLiked($id)); }
    public function deleteSongs(): void { event(new LibraryChanged()); }
    public function scan(): void { event(new ScanDone()); }
    public function ownerTest(): void { event(new OwnerTest()); }
    public function userTest(): void { event(new UserTest()); }
    public function process(): void {
        ProcessAudio::dispatch();
        dispatch(new ProcessAudio());
    }
}
