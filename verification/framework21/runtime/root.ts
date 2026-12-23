import { Module } from '@nestjs/common';
import { RouterModule as RM } from '@nestjs/core';
import { BillingModule, UserModule as Users } from './features';
@Module({ imports: [
  BillingModule, Users,
  RM.register([{ path:'admin',module:BillingModule,children:[{path:'teams',module:Users}]}])
]})
export class App {}
