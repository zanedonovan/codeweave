<?php
namespace App\Events;
class SongLiked {
  public int $id; public function __construct(int $id) { $this->id = $id; }
}
