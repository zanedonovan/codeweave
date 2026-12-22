<?php
namespace App\Listeners;
use App\Events\OwnerTest;
use App\Events\UserTest;
class SendsTestNotification {
    public function handle(OwnerTest|UserTest $event): void {}
}
